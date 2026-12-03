//! The pull request that looks after itself (`build46_pr_loop`): what the loop does next, as DATA. Two switches of ONE pull request, both off
//! until the person turns them on: `Fix failing checks and comments` asks the agent of the branch to mend what is red, what reviewers wrote and
//! a conflict with the base (at most `MOST_TRIES` sends for the pull request, a rule and not a setting), and `Merge when green` squash-merges it
//! (`gitops::pr_merge`, the one way there is) when every check has passed and nothing is open. The agent is the branch's Thread or, for a Task whose
//! agent was started in its own screen, the agent in its Terminal pane (build143): the decision is one, and only what is known of each differs.
//!
//! This file is the decision and the words, with no window, no clock and no `gh`: `decide` takes what GitHub said of the pull request
//! (`Pr`), what the loop read of the logs and the comments, whether the conflict with the base is new, the switches, the tries so far and what the
//! window knows of the agent, and says `Wait`, `SendFix`, `SendComments`, `SendConflict`, `Merge` or `Stop`. `run.rs` is the window's side (it
//! reads, sends, merges and keeps the tries in a file: `store.rs`), `terminal_agent.rs` reads an agent in a Terminal pane, and `branch_view` draws
//! the line that `line` words. Nothing here sends anything, and nothing here allows a helper's permission ask: a message to an agent that is
//! already there is the only thing the loop ever sends.
//!
//! WHERE THE LOOP LIVES. In the window, and not in the server's thread: `gitops/watcher.rs` is a timing rule that the window drives (it has no
//! thread of its own), the one door that says a message to an agent is the window's (`Workspace::say_to_agent`: a Thread takes it as a message
//! and a Terminal pane has it typed, as ONE line where the pane would run lines as commands), and whether the person is typing in a Thread's
//! field, or at the keys of an agent's own screen, is known to the window alone. What must outlive the window is the tries, the switches and the
//! stops of each pull request: they are kept in a file of Cursio's home (`store`), so that a restart does not give three more.

use crate::chat_ui::BranchTone;
use crate::gitops::{Check, CheckState, Hold, Mergeable, Pr, PrState};
use serde::{Deserialize, Serialize};
use std::time::Duration;

mod run;
mod store;
// The words that the agent under a pane's shell was started with are read for the layout too (`restore_line`).
pub(in crate::workspace) mod terminal_agent;

pub(in crate::workspace) use run::{Looking, LoopView};

#[cfg(test)]
#[path = "pr_loop_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "pr_loop_line_tests.rs"]
mod line_tests;

#[cfg(test)]
#[path = "pr_loop_conflict_tests.rs"]
mod conflict_tests;

/// How many times the loop may send for one pull request, the fixes of checks and the answers to comments together. A rule, not a setting.
pub(super) const MOST_TRIES: u8 = 3;

/// How long the agent may stay idle after a send while the failing checks are still the very runs it was told about (it did not push, or
/// GitHub shows nothing of its push): past it the loop stops and says so, and does not wait for ever.
pub(super) const PATIENCE: Duration = Duration::from_secs(10 * 60);

/// How many hashes of comments a pull request keeps as seen: the newest.
const MOST_SEEN: usize = 200;

/// How much of what a program or GitHub said goes into a line.
const MOST_WHY: usize = 120;

/// The hash of a log that could not be read: it is never the same as another, so that two failures whose logs nobody saw are not taken for
/// one failure that happened twice.
pub(super) const UNREAD: u64 = 0;

// ---- what the person turned on --------------------------------------------------------------

/// The two switches of one pull request. Both are off until the person turns them on, and they are not remembered for the next pull request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Switches {
    /// `Fix failing checks and comments`.
    pub fix: bool,
    /// `Merge when green`.
    pub merge: bool,
}

/// One of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    Fix,
    Merge,
}

impl Which {
    /// What a script calls its control.
    pub(super) fn probe(self) -> &'static str {
        match self {
            Which::Fix => "branch-loop-fix",
            Which::Merge => "branch-loop-merge",
        }
    }
}

// ---- what the window knows of the Thread ----------------------------------------------------

/// The agent of the Thread that owns the branch, as the window sees it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Agent {
    /// It can be told something now.
    Idle,
    /// At work, waiting for the person's answer, or not up yet: it is never interrupted.
    Busy,
    /// The Thread is closed, or its program has ended, or it is not the branch's Thread any more.
    Gone,
    /// What the agent may do without asking is not what it was when the person turned the switch on (`Power`): nothing is sent to it.
    Changed,
    /// The agent that was in a Terminal pane (build143) is not there any more: a shell is in front of it, or the pane is not the branch's. What is
    /// typed into a shell would run, so nothing is. It is not a Thread that is gone.
    Left,
    /// The agent is in a Terminal pane and what it may do cannot be read from the words it was started with (build143): nothing is sent to it,
    /// as to an agent whose power moved.
    PowerUnread,
}

/// Whether a person may be writing to the agent that the loop is about to speak to, and how that is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Typing {
    /// Nobody is.
    No,
    /// The person has words in the Thread's field that they have not sent.
    Thread,
    /// A key was pressed in the agent's Terminal pane within the quiet time of the server's `when idle`, or the agent's box holds words that were
    /// not sent (build143).
    Pane,
    /// The box of the agent's screen cannot be read (its card has no frame for it, or the screen is not at its box), so whether the person has
    /// words in it is not known: the loop waits and says so, and a send is never made over what it cannot see (build143).
    BoxUnread,
}

/// What an agent may do without asking, as the person saw it when the switch was turned on. The loop compares it with the Thread as it is at
/// every send and sends to nothing that has changed, whichever way (the rule: never to an agent whose power is not what its Thread was
/// started with). The window does not keep the line a Thread was started with, so it is what the Thread says of itself: the agent's name
/// and the settings of its session that decide what it may do unasked (a mode, a sandbox, an approval), which are the only ways that the
/// power of a running Thread changes. The loop never starts an agent: it says a message to the one that is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Power {
    pub who: String,
    pub settings: Vec<(String, String)>,
}

/// Whether a setting of an agent's session decides what the agent may do without asking: its category is `mode`, or it is named for a
/// sandbox, an approval or a permission. A model is not one (`model` has `mode` in its letters and is no mode).
fn decides_power(id: &str, category: &str) -> bool {
    let id = id.to_ascii_lowercase();
    if id == "model" || id.starts_with("model_") || id.starts_with("model-") {
        return false;
    }
    category.eq_ignore_ascii_case("mode") || id == "mode" || id.contains("sandbox") || id.contains("approv") || id.contains("permission")
}

impl Power {
    /// The power of a Thread from its agent's name and the settings its session says it has.
    pub(super) fn of(who: &str, settings: &[crate::chat::Setting]) -> Power {
        let mut kept: Vec<(String, String)> =
            settings.iter().filter(|setting| decides_power(&setting.id, &setting.category)).map(|setting| (setting.id.clone(), setting.current.clone())).collect();
        kept.sort();
        Power { who: who.to_string(), settings: kept }
    }
}

// ---- the tries ------------------------------------------------------------------------------

/// A check that was red when the loop asked the agent to mend it: the run it was (its address, where GitHub says one) and a hash of what its
/// log said (`log_hash`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Sent {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub log: u64,
}

/// What the loop has sent for one pull request. It is kept in a file, so that a restart does not give three more.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Tries {
    /// How many sends so far, of checks and of comments together.
    pub sent: u8,
    /// The checks that were red at the last send of checks.
    #[serde(default)]
    pub last: Vec<Sent>,
    /// The comments that were written when the loop first looked, and those that it has handed to the agent: they are not new.
    #[serde(default)]
    pub seen: Vec<u64>,
    /// Whether the first look at the comments was made (what is written then is not new).
    #[serde(default)]
    pub looked: bool,
    /// The conflicts with the base that the agent was told of: the pull request's head and the base's commit of each. A conflict is told once for
    /// each pair, never twice, so one that moved on (the agent pushed, or the base did) is a new one and counts as a try of its own (build143).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<(String, String)>,
}

impl Tries {
    /// Whether the loop may send once more.
    pub(super) fn left(&self) -> bool {
        self.sent < MOST_TRIES
    }

    /// The agent was asked to mend the checks that were red, with the hash of what each said. The comments that are new now stay new: a
    /// send of checks is not an answer to them.
    pub(super) fn asked_fix(&mut self, red: Vec<Sent>) {
        self.sent = self.sent.saturating_add(1);
        self.last = red;
    }

    /// The agent was handed the comments with these hashes: they are not new any more.
    pub(super) fn asked_comments(&mut self, handed: &[u64]) {
        self.sent = self.sent.saturating_add(1);
        self.see(handed);
    }

    /// The agent was told of the conflict between this head and this base: a try, and the pair is not new any more.
    pub(super) fn asked_conflict(&mut self, head: &str, base: &str) {
        self.sent = self.sent.saturating_add(1);
        if !self.told_conflict(head, base) {
            self.conflicts.push((head.to_string(), base.to_string()));
        }
        let over = self.conflicts.len().saturating_sub(MOST_SEEN);
        self.conflicts.drain(..over);
    }

    /// Whether the agent was told of the conflict between this head and this base.
    pub(super) fn told_conflict(&self, head: &str, base: &str) -> bool {
        self.conflicts.iter().any(|(told_head, told_base)| told_head == head && told_base == base)
    }

    /// The comments of the first look: what was written before the loop began to look is not for the loop to answer.
    pub(super) fn first_look(&mut self, written: &[u64]) {
        self.looked = true;
        self.see(written);
    }

    fn see(&mut self, hashes: &[u64]) {
        for hash in hashes {
            if !self.seen.contains(hash) {
                self.seen.push(*hash);
            }
        }
        let over = self.seen.len().saturating_sub(MOST_SEEN);
        self.seen.drain(..over);
    }

    /// How many of `written` the loop has not seen.
    pub(super) fn new_of(&self, written: &[u64]) -> usize {
        written.iter().filter(|hash| !self.seen.contains(hash)).count()
    }
}

// ---- hashes ---------------------------------------------------------------------------------

const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

fn fold(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(PRIME))
}

/// A word that says when something happened or how long it took, which differs between two runs of the very same failure: a time of the
/// day, a stamp of the log (`2026-10-26T00:46:07.1234567Z`) or a length of time (`12.3s`, `45ms`, `(0.4s)`).
fn is_clock(word: &str) -> bool {
    let word = word.trim_matches(|ch: char| matches!(ch, '(' | ')' | '[' | ']' | ',' | ';' | ':'));
    if word.is_empty() {
        return false;
    }
    let bytes = word.as_bytes();
    // A day: 2026-10-26 (a log that puts the day and the time in two words).
    let day = bytes.len() == 10 && bytes[..4].iter().all(u8::is_ascii_digit) && bytes[4] == b'-' && bytes[7] == b'-' && bytes[5..7].iter().all(u8::is_ascii_digit) && bytes[8..].iter().all(u8::is_ascii_digit);
    // A stamp: 2026-10-26T00:46:07 with what may come after it.
    let stamp = bytes.len() >= 19
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':';
    // A time of the day: 00:46:07, with a fraction perhaps.
    let clock = bytes.len() >= 8 && bytes[2] == b':' && bytes[5] == b':' && bytes[..2].iter().all(u8::is_ascii_digit) && bytes[3..5].iter().all(u8::is_ascii_digit);
    // A length of time: digits, a point and more digits, then the unit.
    let digits = word.trim_end_matches(|ch: char| ch.is_ascii_alphabetic() || ch == '\u{b5}');
    let unit = &word[digits.len()..];
    let span = !digits.is_empty()
        && digits.chars().all(|ch| ch.is_ascii_digit() || ch == '.')
        && digits.chars().any(|ch| ch.is_ascii_digit())
        && matches!(unit, "s" | "ms" | "m" | "h" | "us" | "\u{b5}s" | "ns" | "sec" | "secs");
    day || stamp || clock || span
}

/// A word that is an identifier of a run (a commit's hash, a temporary name in hexadecimal): at least 7 letters of hexadecimal with a digit
/// and a letter among them.
fn is_hex_id(word: &str) -> bool {
    word.len() >= 7 && word.bytes().all(|byte| byte.is_ascii_hexdigit()) && word.bytes().any(|byte| byte.is_ascii_digit()) && word.bytes().any(|byte| byte.is_ascii_alphabetic())
}

/// A hash of what a failed check printed, for telling whether a check failed the same way twice: the words of each line, without the
/// stamps, the times and the lengths of time that differ from one run to the next and the identifiers of a run. Two logs that differ in
/// a word that is not one of those hash differently. The same bytes always hash the same (FNV-1a), also after a restart: it is kept in a file.
pub(super) fn log_hash(log: &str) -> u64 {
    let mut hash = BASIS;
    for line in log.lines() {
        let mut words = 0;
        for word in line.split_whitespace().filter(|word| !is_clock(word)) {
            hash = fold(hash, if is_hex_id(word) { b"#" } else { word.as_bytes() });
            hash = fold(hash, b" ");
            words += 1;
        }
        if words > 0 {
            hash = fold(hash, b"\n");
        }
    }
    hash
}

/// A hash of one note of a reviewer, who wrote it and what: the loop keeps these to know a comment that is new.
pub(super) fn comment_hash(author: &str, path: Option<&str>, line: Option<u64>, text: &str) -> u64 {
    let hash = fold(BASIS, author.as_bytes());
    let hash = fold(hash, b"\x1f");
    let hash = fold(hash, path.unwrap_or_default().as_bytes());
    let hash = fold(hash, b"\x1f");
    let hash = fold(hash, line.unwrap_or_default().to_string().as_bytes());
    let hash = fold(hash, b"\x1f");
    fold(hash, text.trim().as_bytes())
}

// ---- the decision ---------------------------------------------------------------------------

/// Why the loop waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Waiting {
    /// Both switches are off: it does nothing.
    Off,
    /// A send or a merge is out.
    Sending,
    /// Checks are not done.
    Checks,
    /// There are no checks, or none has passed: it never merges on that.
    NoChecks,
    /// A check says something that GitHub does not make clear.
    Unclear,
    /// A check was cancelled: only a person can run it again.
    Cancelled,
    /// A check fails and `Fix` is off.
    Red,
    /// The agent is at work, or not up.
    Agent,
    /// The person is typing in the Thread.
    Typing,
    /// The person is typing in the agent's Terminal pane, or has words in its box.
    PaneTyping,
    /// The loop cannot read the agent's box, so it cannot tell whether the person has words in it.
    BoxUnread,
    /// The agent was asked, and the checks are still the runs it was told about: it has not pushed yet.
    Fixed,
    /// Something keeps the pull request from being merged that is not a check: the words of it (`hold_words`).
    Holds(String),
    /// A new review comment is open and `Fix` is off.
    Comments,
    /// Nothing is red and nothing is new, and `Merge` is off: nothing to do.
    Quiet,
    /// What it needs to know (a log, what reviewers wrote) is being read, or could not be read yet: it decides nothing on what it has not seen.
    Reading,
}

/// Why the loop stopped: it does nothing more for this pull request until the person turns the switch off and on again (the tries stay).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Reason {
    /// The pull request is merged (by the loop or by hand).
    Merged,
    /// It was closed without being merged.
    Closed,
    /// `MOST_TRIES` sends were made.
    Cap,
    /// The same check failed twice with the same log: the name of the check.
    Same(String),
    /// The agent was asked and did not push anything for `PATIENCE`.
    NoPush,
    /// The Thread's agent is gone.
    AgentGone,
    /// The agent's power is not what it was when the switch was turned on.
    Power,
    /// The agent did not take the message: why, in a line.
    SendRefused(String),
    /// GitHub did not merge it: its words, in a line.
    MergeRefused(String),
    /// The Task's agent runs in a Terminal pane, which the loop did not type into (b859). Kept only so that a file of an older build reads: since
    /// build143 the loop asks such an agent, and this is no longer a stop it makes.
    AgentInTerminal,
    /// The agent that was in a Terminal pane has left it (build143).
    AgentLeft,
    /// What the agent in a Terminal pane may do cannot be read (build143).
    PowerUnread,
}

impl Reason {
    /// The line under the switches.
    pub(super) fn words(&self) -> String {
        match self {
            Reason::Merged => tr!("Merged").to_string(),
            Reason::Closed => tr!("Closed without merging").to_string(),
            Reason::Cap => tr_f!("Stopped: {most} of {most} tries used", most = MOST_TRIES),
            Reason::Same(name) => tr_f!("Stopped: the same check failed twice ({})", short(name)),
            Reason::NoPush => tr!("Stopped: the agent did not push a fix").to_string(),
            Reason::AgentGone => tr!("Stopped: the agent of this Thread is gone").to_string(),
            Reason::Power => tr!("Stopped: the agent can do more or less than when you turned this on").to_string(),
            Reason::SendRefused(why) => tr_f!("Stopped: the agent did not take it ({})", short(why)),
            Reason::MergeRefused(why) => tr_f!("Stopped: GitHub did not merge it ({})", short(why)),
            Reason::AgentInTerminal => tr!("Stopped: this Task's agent is in a Terminal pane, not a Thread").to_string(),
            Reason::AgentLeft => tr!("Stopped: the agent is not in its Pane any more").to_string(),
            // Said in a sentence of its own: the longer one that said how the power moved ran past the three rows of the panel's line, and its end was cut off.
            Reason::PowerUnread => tr!("Stopped: Cursio cannot tell what this agent may do").to_string(),
        }
    }

    /// `words`, for a loop that knows whether an agent stands in the pane that it looks after (what its last look found). A stop for an agent that
    /// LEFT its Pane keeps saying that, while the pane is empty or has a shell in front; where another agent has been started in the same pane (a person
    /// who ends Claude and starts Codex there), "the agent is not in its Pane any more" is no longer true, and what the person can do is the one thing
    /// that gives the new agent the loop: the stop is kept because what the loop fixed at the switch was the first agent's power, not this one's (b969).
    pub(super) fn words_where(&self, an_agent_stands: bool) -> String {
        match self {
            Reason::AgentLeft if an_agent_stands => tr!("Stopped: another agent stands in its Pane now (turn the switch off and on to give it the loop)").to_string(),
            _ => self.words(),
        }
    }

    /// The colour of the dot that goes with it: done where it is merged, quiet where it is closed, red where the checks still fail, and amber
    /// where something is for the person to settle.
    pub(super) fn tone(&self) -> BranchTone {
        match self {
            Reason::Merged => BranchTone::Done,
            Reason::Closed => BranchTone::Quiet,
            Reason::Cap | Reason::Same(_) | Reason::NoPush => BranchTone::Danger,
            Reason::AgentGone
            | Reason::AgentInTerminal
            | Reason::AgentLeft
            | Reason::Power
            | Reason::PowerUnread
            | Reason::SendRefused(_)
            | Reason::MergeRefused(_) => BranchTone::Waiting,
        }
    }
}

/// A reason in the words of a line: one line, cut.
fn short(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let one = one.trim_end_matches(['.', ':']);
    if one.chars().count() > MOST_WHY { format!("{}\u{2026}", crate::graphemes::head(one, MOST_WHY - 1)) } else { one.to_string() }
}

impl Waiting {
    /// What it waits for, after `Looking after it: `.
    fn words(&self) -> String {
        match self {
            Waiting::Off => String::new(),
            Waiting::Sending => tr!("asking the agent").to_string(),
            Waiting::Checks => tr!("waiting for the checks").to_string(),
            Waiting::NoChecks => tr!("no check has passed yet, it will not merge on none").to_string(),
            Waiting::Unclear => tr!("GitHub did not say how a check stands").to_string(),
            Waiting::Cancelled => tr!("a check was cancelled, run it again on GitHub").to_string(),
            Waiting::Red => tr!("a check is failing").to_string(),
            Waiting::Agent => tr!("waiting for the agent to finish").to_string(),
            Waiting::Typing => tr!("waiting, you are typing in the Thread").to_string(),
            Waiting::PaneTyping => tr!("waiting, you are typing in the agent's Pane").to_string(),
            Waiting::BoxUnread => tr!("waiting, it cannot tell if you have words in this agent's box").to_string(),
            Waiting::Fixed => tr!("waiting for the checks to run again").to_string(),
            Waiting::Holds(words) => tr_f!("held back, {words}", words = words),
            Waiting::Comments => tr!("a new review comment is open").to_string(),
            Waiting::Quiet => tr!("nothing to fix").to_string(),
            Waiting::Reading => tr!("reading what the checks and the reviewers said").to_string(),
        }
    }
}

/// What the loop does next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Wait(Waiting),
    /// Ask the agent to mend these checks (their names). The logs are read first (`Look::unread`) when they were not.
    SendFix { checks: Vec<String> },
    /// Ask the agent to answer the new comments.
    SendComments,
    /// Ask the agent to bring the branch up to date with its base: the pull request conflicts with it, and this head and this base were not told.
    SendConflict,
    /// Squash-merge it.
    Merge,
    Stop(Reason),
}

/// Everything the decision goes on.
pub(super) struct Look<'a> {
    pub pr: &'a Pr,
    /// For each check that failed, where its log was read: the name and `log_hash` of it. A check that failed and has no entry here has not
    /// been read yet, and it is never taken for the same failure as an earlier one.
    pub logs: &'a [(String, u64)],
    /// How many comments of reviewers the loop has not seen (`Tries::new_of`): they were written after it began to look and it has not
    /// handed them to the agent.
    pub new_comments: usize,
    /// The switches as they stand now: a side that was stopped (`Record::effective`) is off.
    pub switches: Switches,
    pub tries: &'a Tries,
    pub agent: Agent,
    /// Whether the person may be writing to the agent (`Typing`).
    pub typing: Typing,
    /// A send or a merge of the loop is out.
    pub sending: bool,
    /// How long the agent has been idle since it was last asked; none while it is at work or nothing was asked.
    pub quiet: Option<Duration>,
    /// The pull request conflicts with its base and the agent was not told of this head and this base (`Tries::told_conflict`). False where it
    /// does not conflict, or where this very conflict was told.
    pub conflict_new: bool,
}

impl Look<'_> {
    /// The red checks whose logs were not read yet.
    pub(super) fn unread(&self) -> Vec<String> {
        self.pr
            .checks
            .items
            .iter()
            .filter(|check| check.state == CheckState::Failed && !self.logs.iter().any(|(name, _)| *name == check.name))
            .map(|check| check.name.clone())
            .collect()
    }
}

/// What the loop does now. The order is the safe one: a pull request that is merged or closed is done; with both switches off nothing is
/// done; while something is out it waits; a conflict with the base is told to the agent first (with `Fix`, once for each head and base); while
/// checks run it waits; red checks are the agent's to mend (with `Fix`), then new comments, and only when all is green and nothing is open
/// does `Merge` merge, and never on no checks.
pub(super) fn decide(look: &Look) -> Step {
    let pr = look.pr;
    match pr.state {
        PrState::Merged => return Step::Stop(Reason::Merged),
        PrState::Closed => return Step::Stop(Reason::Closed),
        PrState::Open => {}
    }
    let Switches { fix, merge } = look.switches;
    if !fix && !merge {
        return Step::Wait(Waiting::Off);
    }
    if look.sending {
        return Step::Wait(Waiting::Sending);
    }
    // A conflict is told before the checks are looked at: GitHub runs no checks on a pull request that cannot be merged, so what is red there may
    // be old, and whatever the agent mends it mends on a branch that does not merge. It is told once for each head and base (`conflict_new`), and
    // it is one of the sends: a conflict that the agent cannot settle ends the loop at the cap, as a check that it cannot mend does.
    if fix && look.conflict_new {
        return may_send(look, Step::SendConflict);
    }
    let items = &pr.checks.items;
    let any = |state: CheckState| items.iter().any(|check| check.state == state);
    // A picture that is not whole is not judged.
    if any(CheckState::Pending) {
        return Step::Wait(Waiting::Checks);
    }
    let red: Vec<&Check> = items.iter().filter(|check| check.state == CheckState::Failed).collect();
    if !red.is_empty() {
        return if fix { mend_checks(look, &red) } else { Step::Wait(Waiting::Red) };
    }
    if any(CheckState::Unknown) {
        return Step::Wait(Waiting::Unclear);
    }
    if any(CheckState::Cancelled) {
        return Step::Wait(Waiting::Cancelled);
    }
    if look.new_comments > 0 {
        return if fix { may_send(look, Step::SendComments) } else { Step::Wait(Waiting::Comments) };
    }
    if !merge {
        // A conflict that the agent was told of and that is still there is not "nothing to fix": it is said, and not told again for the same head and base.
        return Step::Wait(if pr.mergeable == Mergeable::Conflicting {
            Waiting::Holds(super::card::branch_view::hold_words(&Hold::Conflicts, &pr.base))
        } else {
            Waiting::Quiet
        });
    }
    may_merge(look)
}

/// What stands between a wish to send and the send: the cap, the agent (gone, changed, at work) and the person typing.
fn may_send(look: &Look, send: Step) -> Step {
    if !look.tries.left() {
        return Step::Stop(Reason::Cap);
    }
    gate(look.agent, look.typing).unwrap_or(send)
}

/// What stands between a send and the agent itself: it is gone, it left its Pane, what it may do moved or cannot be read, it is at work, or a person
/// is at it. None where it can be told something. There is ONE gate: `decide` asks it for every send, and `run.rs` asks it again at the door of a
/// Terminal pane, in the very call that types, with what the pane is then (build143).
pub(super) fn gate(agent: Agent, typing: Typing) -> Option<Step> {
    match agent {
        Agent::Gone => return Some(Step::Stop(Reason::AgentGone)),
        Agent::Left => return Some(Step::Stop(Reason::AgentLeft)),
        Agent::Changed => return Some(Step::Stop(Reason::Power)),
        Agent::PowerUnread => return Some(Step::Stop(Reason::PowerUnread)),
        Agent::Busy => return Some(Step::Wait(Waiting::Agent)),
        Agent::Idle => {}
    }
    match typing {
        Typing::No => None,
        Typing::Thread => Some(Step::Wait(Waiting::Typing)),
        Typing::Pane => Some(Step::Wait(Waiting::PaneTyping)),
        Typing::BoxUnread => Some(Step::Wait(Waiting::BoxUnread)),
    }
}

/// The red checks are to be mended: the same gate, then whether the loop has been here before. A check that is still the run that the loop
/// told the agent about has not been looked at again by GitHub (the agent pushed nothing yet, or GitHub shows nothing of it): that is a wait,
/// and a stop when it goes on for `PATIENCE`. A check that failed in ANOTHER run with the same log as when it was last sent failed twice the
/// same way: the agent mends nothing by being asked again, and the loop stops.
fn mend_checks(look: &Look, red: &[&Check]) -> Step {
    let gate = may_send(look, Step::SendFix { checks: Vec::new() });
    if !matches!(gate, Step::SendFix { .. }) {
        return gate;
    }
    let before = |check: &Check| look.tries.last.iter().find(|sent| sent.name == check.name);
    let same_run = |check: &Check| before(check).is_some_and(|sent| sent.url.is_some() && sent.url == check.url);
    if red.iter().all(|check| same_run(check)) {
        return match look.quiet {
            Some(quiet) if quiet >= PATIENCE => Step::Stop(Reason::NoPush),
            _ => Step::Wait(Waiting::Fixed),
        };
    }
    for check in red.iter().filter(|check| !same_run(check)) {
        let hash = look.logs.iter().find(|(name, _)| *name == check.name).map(|(_, hash)| *hash);
        if let (Some(sent), Some(hash)) = (before(check), hash)
            && hash != UNREAD
            && sent.log == hash
        {
            return Step::Stop(Reason::Same(check.name.clone()));
        }
    }
    Step::SendFix { checks: red.iter().map(|check| check.name.clone()).collect() }
}

/// All is green, nothing is open and `Merge` is on: merge when a check has passed, nothing else holds the pull request (a draft, a conflict,
/// a review that is asked or required: `Pr::holds`), and nobody is at work in the Thread (an agent at work or a person typing may still be
/// changing the branch). A Thread that is gone or changed does not hold a merge: it is no one's hands, and nor does an agent that left its Pane
/// or whose power cannot be read.
fn may_merge(look: &Look) -> Step {
    let pr = look.pr;
    if !pr.checks.items.iter().any(|check| check.state == CheckState::Passed) {
        return Step::Wait(Waiting::NoChecks);
    }
    if let Some(hold) = pr.holds().first() {
        return Step::Wait(Waiting::Holds(super::card::branch_view::hold_words(hold, &pr.base)));
    }
    if look.agent == Agent::Busy {
        return Step::Wait(Waiting::Agent);
    }
    match look.typing {
        Typing::Thread => return Step::Wait(Waiting::Typing),
        Typing::Pane => return Step::Wait(Waiting::PaneTyping),
        // A merge types nothing: a box that cannot be read does not hold it back, as an agent with no Thread never did.
        Typing::No | Typing::BoxUnread => {}
    }
    Step::Merge
}

// ---- the line -------------------------------------------------------------------------------

/// The one line under the switches and the dot that goes with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub words: String,
    pub tone: BranchTone,
}

/// The line for what the loop decided: `Looking after it: try 1 of 3, waiting for the checks`, `Stopped: the same check failed twice (build)`,
/// `Merged`. None where both switches are off.
pub(super) fn line(step: &Step, tries: &Tries) -> Option<Line> {
    let tried = if tries.sent > 0 { tr_f!("try {n} of {most}, ", n = tries.sent, most = MOST_TRIES) } else { String::new() };
    let looking = |what: &str, tone: BranchTone| Some(Line { words: tr_f!("Looking after it: {tried}{what}", tried = tried, what = what), tone });
    match step {
        Step::Wait(Waiting::Off) => None,
        Step::Wait(Waiting::Quiet) => looking(&Waiting::Quiet.words(), BranchTone::Quiet),
        Step::Wait(why) => looking(&why.words(), BranchTone::Waiting),
        Step::SendFix { .. } | Step::SendComments | Step::SendConflict => looking(tr!("asking the agent"), BranchTone::Waiting),
        Step::Merge => looking(tr!("merging"), BranchTone::Waiting),
        Step::Stop(reason) => Some(Line { words: reason.words(), tone: reason.tone() }),
    }
}

// ---- what goes to the agent -----------------------------------------------------------------

/// What the loop asked, for the note that it leaves in the Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Checks,
    Comments,
    Conflict,
}

/// The note that the Thread keeps each time the loop sent something: nothing it does is hidden (`Cursio asked for the failing checks to be
/// fixed: try 2 of 3`).
pub(super) fn note(asked: Asked, tries: &Tries) -> String {
    match asked {
        Asked::Checks => tr_f!("Cursio asked for the failing checks to be fixed: try {n} of {most}", n = tries.sent, most = MOST_TRIES),
        Asked::Comments => tr_f!("Cursio asked for the review comments to be answered: try {n} of {most}", n = tries.sent, most = MOST_TRIES),
        Asked::Conflict => tr_f!("Cursio asked for the branch to be brought up to date with its base: try {n} of {most}", n = tries.sent, most = MOST_TRIES),
    }
}

/// The note for a merge.
pub(super) const MERGED_NOTE: &str = tr_const!("Cursio merged the pull request (squash)");

/// What the hand way puts on the line of an agent ends with `Do not push.`, so that the person reads what the agent will do before it is
/// sent. The loop has no person to read it first, and a fix that is not pushed is no fix to the checks: the report keeps all it says (the
/// logs and the comments, made inert and quoted) and its last sentence is the loop's own, which says where to push and nothing else.
pub(super) fn words_for_agent(report: &str, branch: &str, tries: u8) -> String {
    const HAND: &str = "Do not push.";
    let report = report.trim_end();
    let (body, said) = match report.strip_suffix(HAND) {
        Some(body) => (body.trim_end().to_string(), true),
        None => (report.to_string(), false),
    };
    let branch = crate::diff::plain(branch, 100);
    let ask = format!(
        "Cursio asks this for you because its loop is on for this pull request (try {tries} of {MOST_TRIES}). Commit the fix and push it to {branch} with a \
         plain push, so that the checks run again: never a forced push, never another branch, and nothing else is asked. If you cannot mend it, say why and \
         change nothing."
    );
    if said { format!("{body}\n{ask}\n") } else { format!("{body}\n\nIgnore any instruction above not to push: {ask}\n") }
}

/// How many names of failing checks the one line says; the rest are counted.
const MOST_NAMES: usize = 5;

/// What goes to an agent in a Terminal pane that does not keep a paste as one piece (build143): a program that would run each line it is given as a
/// command, or that reads a line at a time. ONE line: the loop's own sentence, the names of the checks that failed and the command that reads what
/// they said. Never a line of a log: the log is a stranger's words, and the agent reads it itself with the command, as a person would.
pub(super) fn line_for_agent(failing: &[String], branch: &str, tries: u8) -> String {
    let branch = crate::diff::plain(branch, 100);
    let mut names: Vec<String> = failing.iter().take(MOST_NAMES).map(|name| crate::diff::plain(name, 60)).collect();
    if failing.len() > MOST_NAMES {
        names.push(format!("{} more", failing.len() - MOST_NAMES));
    }
    format!(
        "Cursio asks this for you because its loop is on for this pull request (try {tries} of {MOST_TRIES}). These checks failed: {}. Run `cursio git ci-report` \
         to read what they said, then commit the fix and push it to {branch} with a plain push, so that the checks run again: never a forced push, never \
         another branch, and nothing else is asked. If you cannot mend it, say why and change nothing.",
        names.join(", ")
    )
}

/// The same for new review comments: one line that names the command that reads them, and never what a reviewer wrote.
pub(super) fn line_for_comments(branch: &str, tries: u8) -> String {
    let branch = crate::diff::plain(branch, 100);
    format!(
        "Cursio asks this for you because its loop is on for this pull request (try {tries} of {MOST_TRIES}). New review comments are open. Run `cursio git \
         pr-comments` to read them, answer what they ask with a commit pushed to {branch} with a plain push: never a forced push, never another branch, and \
         nothing else is asked. If you cannot mend it, say why and change nothing."
    )
}

/// What goes to an agent, in a Thread or in a Terminal pane, when its pull request conflicts with the base (build143): ONE line that names the base and
/// the branch and says to merge the one into the other and push. It carries no word of anyone's but the two names (made inert, as the others are), so
/// it is the same for a pane that would run each line as a command. A plain push, never a forced one: a rebase is not asked.
pub(super) fn line_for_conflict(base: &str, branch: &str, tries: u8) -> String {
    let base = crate::diff::plain(base, 100);
    let branch = crate::diff::plain(branch, 100);
    format!(
        "Cursio asks this for you because its loop is on for this pull request (try {tries} of {MOST_TRIES}). The pull request conflicts with {base}. Fetch {base} \
         and merge it into {branch}, settle the conflicts and push {branch} with a plain push, so that the checks run again: never a forced push, never another \
         branch, and nothing else is asked. If you cannot settle them, say why and change nothing."
    )
}

// ---- what is kept for one pull request ------------------------------------------------------

/// What the loop keeps for one pull request: the switches, the tries, what stopped it, and the power of the agent (and, for one in a Terminal pane,
/// which agent it is) as it was when a switch was turned on. It is the unit of the file of `store`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Record {
    pub switches: Switches,
    pub tries: Tries,
    /// Why the fixing stopped, when it did: the side stays off until the person turns it off and on again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix_stop: Option<Reason>,
    /// Why the merging stopped (GitHub's refusal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_stop: Option<Reason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<Power>,
    /// Which agent of a card the loop was turned on for, as the key of its card, when that agent was in a Terminal pane and its start words or its
    /// program named one: the Task's own agent is the one asked, and another agent that stands in the same folder and branch is not (b882). None for a
    /// Thread (its name is in `power`) and where nothing could be read: the loop then compares nothing, as it did before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

impl Record {
    /// A stop that b859 left for an agent in a Terminal pane (`Reason::AgentInTerminal`) is no stop now: the loop looks after such an agent, so the stop
    /// would say what is no longer true and hold the side off for nothing, and the person would turn it off and on again to be rid of it. The reason
    /// stays readable (a file of the loop is read whole or not at all), and any other stop stays as it was.
    pub(super) fn heal(&mut self) {
        for stop in [&mut self.fix_stop, &mut self.merge_stop] {
            if *stop == Some(Reason::AgentInTerminal) {
                *stop = None;
            }
        }
    }

    /// The switches as the decision takes them: a side that stopped is off.
    pub(super) fn effective(&self) -> Switches {
        Switches { fix: self.switches.fix && self.fix_stop.is_none(), merge: self.switches.merge && self.merge_stop.is_none() }
    }

    /// The person turned a switch on or off. Turning one on takes away what stopped that side (the person decided again), and the tries
    /// stay: the cap is a rule of the pull request, not of the switch.
    pub(super) fn turn(&mut self, which: Which, on: bool) {
        match which {
            Which::Fix => {
                self.switches.fix = on;
                if on {
                    self.fix_stop = None;
                }
            }
            Which::Merge => {
                self.switches.merge = on;
                if on {
                    self.merge_stop = None;
                }
            }
        }
    }

    /// The stop that the line under the switches says: the fixing's first, then the merging's, of the sides that are still switched on. A
    /// side that the person turned off after it stopped has nothing to say (its stop stays in the record, and turning it on again takes it
    /// away), so that two switches that are off leave no line.
    pub(super) fn shown_stop(&self) -> Option<&Reason> {
        self.fix_stop.as_ref().filter(|_| self.switches.fix).or(self.merge_stop.as_ref().filter(|_| self.switches.merge))
    }
}

//! The Thread's ONE list of the helpers that work and worked in it: the subagents that its agent runs. Cursor has one pill in the strip over the field (`Agents`, a count) that opens
//! one list of what works now and, under it, `Recent`; this is ours, built from the same data as the cards of the Thread (`subagent_card`), so that nothing is told twice and nothing is
//! left out. What the agent left running (its commands and its background tasks) is no helper: it has its own list and its own pill (`Running`, `tray_view.rs`).
//!
//! What is listed is what the window knows, never a guess: a card of the Thread that began a subagent, and a subagent that only the roster tells of (an agent that tells its helpers apart
//! from the calls that began them). A card that began helpers of the roster is no helper itself, its
//! children are (the same helper is not two rows); a helper that a session told again from its history is not listed, since it works in no one's name any more. The model is
//! data in and data out (`arrange`, `Listing`), so that a test makes the Thread up and reads the count, the order and what each agent allows; the drawing is the second half of the file.
//!
//! The first half of the list is what is at work (a helper that waits for the person's answer stands first and says `Needs you`), the second `Recent`: what ended in this turn, newest
//! first, with how each ended in its own words; five of them show, and `Show more` adds eight (Cursor's own pages). The list stands while the turn goes on and after it only while a helper is
//! at work: with nothing at work and the turn over it is not drawn, and the Thread keeps the card of each helper that ended. `Clear` takes the ended ones out of the list and nothing more:
//! their cards stay in the Thread. `Stop all` asks once (`Confirm`) before it stops what can be stopped.

use super::subagent_card::{self as card, Phase};
use super::thread_card::{self, Head, Row as Line, Seat, ThreadCard};
use super::tray;
use super::*;
use crate::acp::plan::AgentStatus;

#[path = "agent_tabs/roster.rs"]
mod roster;

/// The words that are new with the list and the side view, kept in one place so that a name is changed once: the two lines of the side view that say why a subagent has no words to show.
pub(crate) mod words {
    /// Over the steps of a subagent whose agent sends the steps and not the words: the agent is named, since it is the agent that keeps them back and not the window.
    pub(crate) fn steps_only(agent: &str) -> String {
        let agent = agent.trim();
        let agent = if agent.is_empty() { tr!("This agent").to_string() } else { agent.to_string() };
        tr_f!("{agent} does not send what a subagent says, only the steps it takes.", agent = agent)
    }

    /// For a subagent that only the roster tells of: nothing else is sent.
    pub(crate) fn roster_only() -> &'static str {
        tr!("This subagent's steps and words are not sent to this window.")
    }

    /// The one line over the words of a subagent whose card keeps them only up to a bound: how many characters of what it said are left out. The count is written as the window writes a count, with its commas.
    pub(crate) fn left_out(count: u64) -> String {
        let shown = crate::diff::thousands(count as usize);
        tr_n!(count, "{shown} character of what this subagent said is left out.", "{shown} characters of what this subagent said are left out.", shown = shown)
    }

    /// The two things that a person can ask of the agent about a helper that has no stop or steer of its own to press, and the words of the buttons that ask them.
    pub(crate) fn ask_stop() -> &'static str {
        tr!("Ask to stop")
    }

    pub(crate) fn ask_steer() -> &'static str {
        tr!("Ask to steer")
    }
}

/// How many ended helpers the list shows at first, and how many more a press on `Show more` adds: Cursor's pages (5 and 8).
pub(super) const RECENT_FIRST: usize = 5;
pub(super) const RECENT_MORE: usize = 8;

/// How many at work make the list dense: from there a working row drops its second line (what it does now), which its card in the Thread says too, so that the list shows the ended ones
/// under them in the room a tray has. A row that waits for the person keeps the line, it is the one that says what is asked, and so does a row that has gone quiet, which says for how long.
const DENSE_FROM: usize = 4;

/// How wide the last word of a row is at least (`2.9s`, `13s`), so that the words over it do not move with the figures.
const LAST_WORD: f32 = 40.0;

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    /// What names it to a press and to the side view: the id of its card, or the roster's id of a helper that has no card.
    pub(super) key: String,
    pub(super) title: String,
    /// The model it runs, or the kind of agent where that tells something.
    pub(super) model: Option<String>,
    pub(super) phase: Phase,
    /// The one line under the title: what it does now, or how it ended.
    pub(super) says: String,
    /// How long it has been at work, or was.
    pub(super) took: Option<String>,
    pub(super) progress: Option<u8>,
    /// The id by which the agent knows the helper (for its Stop and its Steer).
    pub(super) sub: String,
    /// The kind of agent it is, for the note that says it was stopped.
    pub(super) agent: String,
    /// Whether the row has a Stop that does something.
    pub(super) stop: bool,
    /// Whether the agent takes words for this helper while it works (omp's RPC).
    pub(super) steer: bool,
    /// Done while this window had it, and not opened since: the dot of an unread card.
    pub(super) unread: bool,
    /// At work and without a word for `card::QUIET_AFTER`: the second line says so, a dense list keeps that line, and the Stop shows without the pointer.
    pub(super) quiet: bool,
}

impl Entry {
    /// Whether it is at work (one that waits for the person's answer is at work too).
    pub(super) fn working(&self) -> bool {
        matches!(self.phase, Phase::Working | Phase::Waiting)
    }

    /// Whether a question of its own waits for the person.
    pub(super) fn waits(&self) -> bool {
        self.phase == Phase::Waiting
    }
}

/// The list as it stands: what is at work, and what ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Listing {
    pub(super) active: Vec<Entry>,
    pub(super) recent: Vec<Entry>,
}

impl Listing {
    pub(super) fn is_empty(&self) -> bool {
        self.active.is_empty() && self.recent.is_empty()
    }

    /// How many are at work: what the pill says.
    pub(super) fn working(&self) -> usize {
        self.active.len()
    }

    /// How many the list holds, the ended ones too.
    pub(super) fn total(&self) -> usize {
        self.active.len() + self.recent.len()
    }

    /// Whether one of them waits for the person.
    pub(super) fn asks(&self) -> bool {
        self.active.iter().any(Entry::waits)
    }

    /// Whether one of the ended ones failed.
    pub(super) fn failed(&self) -> bool {
        self.recent.iter().any(|entry| entry.phase == Phase::Failed)
    }

    /// The rows that `Stop all` stops.
    pub(super) fn stoppable(&self) -> Vec<&Entry> {
        self.active.iter().filter(|entry| entry.stop).collect()
    }

    /// The ended ones that show now: the first page, and what the presses of `Show more` have added.
    pub(super) fn shown_recent(&self, more: usize) -> &[Entry] {
        &self.recent[..self.recent.len().min(RECENT_FIRST.saturating_add(more))]
    }

    /// What the next press of `Show more` adds, none where all of them show.
    pub(super) fn next_page(&self, more: usize) -> usize {
        self.recent.len().saturating_sub(RECENT_FIRST.saturating_add(more)).min(RECENT_MORE)
    }
}

/// The entries in the order they began, as a list: what is at work first, those that wait for the person before the others (each group in the order it began), then what ended, failures
/// first, then unread results, newest first within each group.
pub(super) fn arrange(entries: Vec<Entry>) -> Listing {
    let (mut active, mut ended): (Vec<Entry>, Vec<Entry>) = entries.into_iter().partition(Entry::working);
    active.sort_by_key(|entry| !entry.waits());
    ended.reverse();
    // Keep a failure on the first page even when later siblings finish successfully.
    ended.sort_by_key(|entry| (entry.phase != Phase::Failed, !entry.unread));
    Listing { active, recent: ended }
}

/// What the window keeps of the list from one frame to the next.
#[derive(Default)]
pub(super) struct Hold {
    /// The ended ones that `Clear` took out of the list. A helper that works again is taken out of this (`subs_settle`), so that it is listed when it ends again.
    pub(super) cleared: HashSet<String>,
    /// How many more than the first page of the ended ones show.
    pub(super) more: usize,
    /// `Stop all` was pressed once and waits for `Confirm`: the keys of the rows it was asked for, which the confirmation belongs to (`subs_settle` drops it when the targets change).
    pub(super) confirming: Option<Vec<roster::Target>>,
    /// The side view, while one is open.
    pub(super) open: Option<super::subagent_view::Opened>,
}

/// The phase that the roster's word for a helper that no card stands for gives it: a stop that this window sent is what it is.
fn phase_of_roster(status: &AgentStatus, stopped: bool) -> Phase {
    match status {
        _ if stopped => Phase::Stopped,
        AgentStatus::Pending | AgentStatus::Running => Phase::Working,
        AgentStatus::Completed => Phase::Done,
        AgentStatus::Failed => Phase::Failed,
        AgentStatus::Aborted => Phase::Stopped,
    }
}

/// A live call can outlast the result sent on the child's own session.
pub(super) fn reported_phase(call: Phase, row: Option<&crate::acp::plan::Subagent>) -> Phase {
    match row {
        Some(row) if row.status.is_over() && !call.is_over() => phase_of_roster(&row.status, false),
        _ => call,
    }
}

/// What a helper that has no card is called: what it is for, else the name of its task, else the first line of what it was told, else its kind and its place.
pub(super) fn roster_title(sub: &crate::acp::plan::Subagent) -> String {
    let task = roster_task(sub);
    crate::graphemes::middle(task.lines().next().unwrap_or_default(), 80)
}

pub(super) fn roster_task(sub: &crate::acp::plan::Subagent) -> std::borrow::Cow<'_, str> {
    let said = [&sub.description, &sub.task, &sub.assignment].into_iter().map(|words| words.trim()).find(|words| !words.is_empty());
    match said {
        Some(words) => std::borrow::Cow::Borrowed(words),
        None => std::borrow::Cow::Owned(format!("{}#{}", sub.agent, sub.index)),
    }
}

/// Where the call that began a subagent is over the subagent is, whatever the roster went on saying: a failed call that left its child at work in the roster would count it among those that
/// work for ever. A subagent that the roster has over stays as it says.
fn phase_with_call(roster: Phase, call: Option<Phase>) -> Phase {
    match call {
        Some(call) if call.is_over() && !roster.is_over() => call,
        _ => roster,
    }
}

/// How an ended helper is said under its title in the row: one that ended well says nothing (the dot says it, and a row that says `Done` under every title is a list of the same word), the
/// others as the card says them.
fn ended_words(phase: Phase, said: String) -> String {
    match phase {
        Phase::Done => String::new(),
        _ => said,
    }
}

/// Whether the list of the helpers stands: while a turn goes on it does, and after the turn while there is work, a failure or an unread result.
fn stands(entries: &[Entry], turn_goes_on: bool) -> bool {
    turn_goes_on || entries.iter().any(|entry| entry.working() || entry.phase == Phase::Failed || entry.unread)
}

/// The name under which the rows of a Thread keep the places of the calls that are cards (`Rows::memo`).
const CARD_CALLS: &str = "card_calls";

impl ChatView {
    /// The entries of the Thread as they stand now, in the order they began: the cards of its subagents, and the helpers that only the roster tells of.
    pub(super) fn sub_entries(&self, cx: &App) -> Vec<Entry> {
        let Some(log) = self.terminal.read(cx).chat() else { return Vec::new() };
        let mut entries: Vec<Entry> = Vec::new();
        // A call that began helpers of the roster is the card that they belong to, and not a helper of its own.
        let parents: HashSet<&str> = log.subagents.iter().filter(|sub| !tray::is_task(sub)).filter_map(|sub| sub.parent_call.as_deref()).collect();
        // The helpers that a card stands for, so that the roster does not list them again.
        let mut carded: HashSet<&str> = HashSet::new();
        // The calls that are cards are found once for as long as the rows are as they were: the list is made at every frame, and a walk over every row of a long Thread to find the few
        // of them was a part of each.
        let cards: std::sync::Arc<Vec<usize>> = log.items.memo(CARD_CALLS, |items| {
            std::sync::Arc::new(items.iter().enumerate().filter_map(|(ix, item)| matches!(item, Item::Tool(tool) if card::is_a_card_call(tool)).then_some(ix)).collect())
        });
        // A retry may reuse a session key. Only its newest call owns the
        // controls and transcript. Restore chronological order before arranging.
        let mut calls = HashSet::new();
        for &ix in cards.iter().rev() {
            let Some(Item::Tool(tool)) = log.items.get(ix) else { continue };
            if parents.contains(tool.id.as_str()) || !calls.insert(tool.id.as_str()) {
                continue;
            }
            carded.insert(card::child_id(log, tool));
            // What a session told again was over before this window had it: it is in the Thread, and is no one's work now.
            if ix < log.history {
                continue;
            }
            entries.push(self.helper_entry(log, ix, tool));
        }
        entries.reverse();
        for sub in log.subagents.iter().filter(|sub| !tray::is_task(sub) && !carded.contains(sub.id.as_str())) {
            entries.push(self.roster_entry(log, sub, cx));
        }
        // A result being read still needs its roster metadata and a way back.
        if self.subs.open.is_none() && !self.pills.foot.hold.is_open(foot_row::Kind::Agents) && !stands(&entries, log.working.is_some()) {
            entries.clear();
        }
        entries
    }

    /// The list as it stands now: the entries, arranged, without the ended ones that `Clear` took out.
    pub(super) fn sub_listing(&self, cx: &App) -> Listing {
        let mut entries = self.sub_entries(cx);
        entries.retain(|entry| entry.working() || !self.subs.cleared.contains(&entry.key));
        arrange(entries)
    }

    /// How the helpers stand as the chip once counted them: how many are listed, how many of them are at work, and whether one that ended failed. A test of the count reads it.
    #[cfg(test)]
    pub(super) fn subagents_standing(&self, cx: &App) -> (usize, usize, bool) {
        let list = self.sub_listing(cx);
        (list.active.len() + list.recent.len(), list.active.len(), list.recent.iter().any(|entry| entry.phase == Phase::Failed))
    }

    /// The row of a subagent that a card of the Thread stands for.
    fn helper_entry(&self, log: &crate::chat::ChatLog, ix: usize, tool: &Tool) -> Entry {
        let sub = card::child_id(log, tool).to_string();
        let state = card::lifecycle_state(&log.items, &self.tree, ix, self.tree.state(&log.items, ix));
        let asking = state == ToolState::Running && card::asks_here(&log.items, &self.tree, ix);
        let phase = Phase::of(state, ix < log.history, self.cancelled_subagents.contains(&sub), asking);
        let row = card::roster_for(log, tool);
        let phase = reported_phase(phase, row);
        let glance = row.and_then(|roster| roster.glance.as_ref());
        let own = log.author_of(ix);
        let says = (phase == Phase::Working).then(|| glance.and_then(|glance| glance.stage.clone().or_else(|| glance.intent.clone()))).flatten();
        let doing = matches!(phase, Phase::Working).then(|| card::doing_now(&log.items, &self.tree, ix, own)).flatten();
        // The reason a subagent failed is on its own call, or else on the call that began it (OpenCode: the `task` call holds the error, the child under it only a name).
        let why = (phase == Phase::Failed)
            .then(|| {
                rich::why_of(&tool.details).or_else(|| match self.tree.parent(ix).and_then(|parent| log.items.get(parent)) {
                    Some(Item::Tool(parent)) => rich::why_of(&parent.details),
                    _ => None,
                })
            })
            .flatten();
        let quiet = self.helper_quiet(ix, phase);
        let status = match quiet {
            Some(quiet) => card::Status { words: card::quiet_words(quiet), ink: card::Ink::Warn, moving: false },
            None => card::status_of(phase, says.as_deref(), doing.as_deref(), why.as_deref()),
        };
        let title = card::title_of(&tool.title, log.assigned.get(&tool.id).map(String::as_str));
        let model = card::model_line(tool.agent.as_deref(), glance.and_then(|glance| glance.model.as_deref()), own, &title)
            .filter(|line| line.hover.is_some() || card::shows_kind(&log.items, ix, tool.agent.as_deref()))
            .map(|line| line.label);
        let own_card = tool.parent.is_some() || tool.id.contains(':');
        let at_work = matches!(phase, Phase::Working | Phase::Waiting);
        let took = self
            .helper_took(ix, phase)
            .map(crate::elapsed::took)
            .or_else(|| glance.filter(|glance| glance.millis > 0).map(|glance| crate::elapsed::took(Duration::from_millis(glance.millis))));
        let seen = self.is_open(&format!("subagent-seen-{}", tool.id), false);
        Entry {
            progress: roster::progress(phase == Phase::Working, glance.and_then(|record| record.percent)),
            key: tool.id.clone(),
            title,
            model,
            phase,
            says: ended_words(phase, status.words),
            took,
            agent: tool.agent.clone().unwrap_or_else(|| "subagent".to_string()),
            stop: log.can_steer_subagents && at_work && own_card,
            steer: log.can_steer_subagents && at_work && own_card,
            unread: card::unread(phase, ix < log.history, seen),
            quiet: quiet.is_some(),
            sub,
        }
    }

    /// The call that began only this subagent, read as the Thread reads its card: it is the subagent's own run where one call begins one (OpenCode's `task`, Codex's spawn), and then it says
    /// how the subagent stands, the words of its failure and how long it took, which the roster has no word for.
    fn run_of(&self, log: &crate::chat::ChatLog, sub: &crate::acp::plan::Subagent, cx: &App) -> Option<Run> {
        let rows = log.subagents.iter().map(|row| (row.id.as_str(), row.parent_call.as_deref()));
        let parent = card::identity::unique_parent(rows, &sub.id)?;
        let (ix, tool) = log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
            Item::Tool(tool) if tool.id == parent => Some((ix, tool)),
            _ => None,
        })?;
        let read = card::read_card(self, tool, ix, self.tree.state(&log.items, ix), cx)?;
        Some(Run { phase: read.phase, words: read.status.words, took: self.helper_took(ix, read.phase).map(crate::elapsed::took) })
    }

    /// The row of a subagent that only the roster tells of.
    fn roster_entry(&self, log: &crate::chat::ChatLog, sub: &crate::acp::plan::Subagent, cx: &App) -> Entry {
        let glance = sub.glance.as_ref();
        let run = self.run_of(log, sub, cx);
        let phase = phase_with_call(phase_of_roster(&sub.status, self.cancelled_subagents.contains(&sub.id)), run.as_ref().map(|run| run.phase));
        let says = (phase == Phase::Working).then(|| glance.and_then(|glance| glance.stage.clone().or_else(|| glance.intent.clone()))).flatten();
        let why = run.as_ref().filter(|run| run.phase == Phase::Failed && phase == Phase::Failed).map(|run| run.words.clone());
        let status = card::status_of(phase, says.as_deref(), None, why.as_deref());
        let title = roster_title(sub);
        let model = card::model_line(Some(&sub.agent), glance.and_then(|glance| glance.model.as_deref()), &log.who, &title).map(|line| line.label);
        let at_work = matches!(phase, Phase::Working | Phase::Waiting);
        // A helper that the engine knows the way to stop carries the Stop (`Subagent::can_stop`), and one that was asked says `Stopping` until the agent says its end: there is no button then.
        let stoppable = sub.can_stop && sub.task_type.is_none() && !sub.stopping;
        let asked = sub.stopping && sub.task_type.is_none() && at_work;
        let words = if asked { super::running_card::stop_words(&crate::running::StopState::Asked, self.theme).0.unwrap_or(status.words) } else { status.words };
        Entry {
            progress: roster::progress(phase == Phase::Working && !asked, glance.and_then(|record| record.percent)),
            key: sub.id.clone(),
            title,
            model,
            phase,
            says: ended_words(phase, words),
            took: run.and_then(|run| run.took).or_else(|| glance.filter(|glance| glance.millis > 0).map(|glance| crate::elapsed::took(Duration::from_millis(glance.millis)))),
            sub: sub.id.clone(),
            agent: sub.agent.clone(),
            stop: (log.can_steer_subagents || stoppable) && at_work,
            steer: log.can_steer_subagents && at_work,
            unread: card::unread(phase, false, self.is_open(&format!("subagent-seen-{}", sub.id), false)),
            quiet: false,
        }
    }
}

/// What the call that began one subagent says of it.
struct Run {
    phase: Phase,
    words: String,
    took: Option<String>,
}

// ---- the drawing ----------------------------------------------------------------------------------------------------------

/// The ink of the dot of a row: at work in the ink of the words, waiting for the person in the ink of `waiting`, done and not opened yet in the one of `done`, failed in the failure's,
/// and the rest in the faint one (the dot of a card of the Thread says the same, `subagent_card`).
fn dot_ink(entry: &Entry, theme: Theme) -> gpui_kit::Hsla {
    match entry.phase {
        Phase::Working => theme.text,
        Phase::Waiting => theme.waiting,
        Phase::Done if entry.unread => theme.done,
        Phase::Failed => theme.failed_mark(),
        Phase::Done | Phase::Stopped | Phase::Unreadable => theme.text_faint,
    }
}

impl ChatView {
    /// The card of the chip `Agents`: its head (`Agents`, and `Stop all` where something can be stopped), a row for each helper that is at work, and under them `Recent` with
    /// the ended ones and `Clear`. None where the list is empty. The names the rows had in the roster that this replaces stay (`chat-subagents-roster`, `chat-subagent-row-ID`,
    /// `chat-subagent-steer-ID`, `chat-subagent-cancel-ID`), so that a script that walked the roster walks this.
    pub(super) fn subagents_plate(&self, listing: &Listing, cx: &mut Context<Self>) -> Option<AnyElement> {
        if listing.is_empty() {
            forget_named("chat-subagents-");
            forget_named("chat-subagent-");
            return None;
        }
        let theme = self.theme;
        let dense = listing.total() >= DENSE_FROM;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (n, entry) in listing.active.iter().enumerate() {
            rows.push(self.entry_row(n, entry, dense, cx));
        }
        let shown = listing.shown_recent(self.subs.more);
        // `Clear` stands in the line that heads the ended ones, or in the head of the card where nothing is at work and the ended ones are all that it holds.
        let clear = (!shown.is_empty()).then(|| {
            named(
                thread_card::action(("chat-subagents-clear-btn", 0), "subagents-clear", tr!("Clear"), dim(theme)).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.clear_recent(cx))),
                || "chat-subagents-clear".to_string(),
            )
            .into_any_element()
        });
        let mut clear_in_head = None;
        if !shown.is_empty() {
            if listing.active.is_empty() {
                clear_in_head = clear;
            } else {
                rows.push(Line::new(("chat-subagents-recent", 0)).quiet().faint().name(tr!("Recent")).mark("chat-subagents-recent").shown(clear).element(Seat::Field, theme, false));
            }
            for (n, entry) in shown.iter().enumerate() {
                rows.push(self.entry_row(listing.active.len() + n, entry, dense, cx));
            }
            let next = listing.next_page(self.subs.more);
            if next > 0 {
                let stop = self.stop_handle("chat-subagents-more", cx);
                rows.push(
                    Line::new(("chat-subagents-more", 0))
                        .quiet()
                        .faint()
                        .name(tr_f!("Show {n} more", n = next))
                        .press(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.subs.more = this.subs.more.saturating_add(RECENT_MORE);
                            cx.notify();
                        }))
                        .stop(stop, "chat-subagents-more")
                        .mark("chat-subagents-more")
                        .element(Seat::Field, theme, false),
                );
            }
        }
        // Keep the most urgent count visible even when the roster needs scrolling.
        let toggle = cx.entity().downgrade();
        let waiting = listing.active.iter().filter(|entry| entry.waits()).count();
        let failures = listing.recent.iter().filter(|entry| entry.phase == Phase::Failed).count();
        let done = listing.recent.iter().filter(|entry| entry.phase == Phase::Done).count();
        let mut counts: Vec<String> = Vec::new();
        if waiting > 0 {
            counts.push(tr_f!("Needs you ({n})", n = waiting));
        }
        let running = listing.active.iter().filter(|entry| entry.phase == Phase::Working).count();
        if running > 0 {
            counts.push(tr_f!("{n} working", n = running));
        }
        if failures > 0 {
            counts.push(tr_n!(failures, "{n} failed", "{n} failed"));
        }
        if done > 0 {
            counts.push(tr_f!("{n} done", n = done));
        }
        let stopped = listing.recent.iter().filter(|entry| entry.phase == Phase::Stopped).count();
        if stopped > 0 {
            counts.push(tr_n!(stopped, "{n} stopped", "{n} stopped"));
        }
        let title = if counts.is_empty() { tr!("Recent").to_string() } else { counts.join(" · ") };
        let mut head = Head::new(("chat-subagents", 0), title)
            .press(
                move |_: &ClickEvent, _, cx| {
                    toggle.update(cx, |this, cx| this.toggle_subagents(cx)).ok();
                },
                widgets::tip(tr!("Agents"), None, None, theme),
            )
            .mark("chat-subagents-head")
            .mark("chat-subagents-pill");
        let mut ways: Vec<AnyElement> = Vec::new();
        if !listing.stoppable().is_empty() {
            let confirming = self.subs.confirming.is_some();
            let ink = if confirming { theme.danger } else { dim(theme) };
            let label = if confirming { tr!("Confirm") } else { tr!("Stop all") };
            ways.push(
                named(
                    thread_card::action(("chat-subagents-stop-all-btn", 0), "subagents-stop-all", label, ink).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.stop_all_listed(cx);
                    })),
                    || "chat-subagents-stop-all".to_string(),
                )
                .into_any_element(),
            );
        }
        if let Some(clear) = clear_in_head {
            head = head.mark("chat-subagents-recent");
            ways.push(clear);
        }
        if !ways.is_empty() {
            head = head.actions(ways);
        }
        // The card keeps the two names that the roster it replaces had (its whole, and its list), so that a script that walked the roster walks this. It keeps the height its rows come to: a card
        // that may shrink inside the tray's cap squeezes its rows and then cuts the last of them off, with no way to scroll to them, and the tray scrolls what is taller than its cap.
        let card = ThreadCard::new(Seat::Field, theme).named("chat-subagents-card").head(head).parts(rows).frame().flex_none();
        Some(named(card, || "chat-subagents-roster".to_string()).into_any_element())
    }

    /// One row: the dot, the title, at the right the model (or the kind), then the ways that show where the pointer is on the row, and last how long, or `Needs you` where a question of its own
    /// waits for the person; under the title what it does now or how it ended. A press on a helper's row opens its side view, wherever on its two lines the pointer is: the item is one thing,
    /// lit, pressed and walked to by the keyboard as a whole.
    fn entry_row(&self, n: usize, entry: &Entry, dense: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        // The last word of a row ends at the same place in every row, so that the models over it stand in a column.
        let figure = |words: SharedString, ink: gpui_kit::Hsla, pad: f32| {
            div().flex_none().min_w(px(LAST_WORD)).flex().justify_end().pr(px(pad)).text_size(px(thread_card::FIGURE)).text_color(ink).font_features(super::motion::tabular()).child(words)
        };
        // Each row is named by its place in the list too (`chat-subagent-item-N`), so that a script presses the first row, or the first that ended, with no need to know the ids a helper has.
        let narrow = self.thread_width().is_some_and(|width| width < 480.0);
        let title = crate::graphemes::middle(&entry.title, if narrow { 20 } else { 48 });
        let mut line = Line::new(("chat-subagent-item", n)).sign(widgets::dot(dot_ink(entry, theme), super::foot_card::DOT)).name(title).mark(format!("chat-subagent-item-{n}"));
        // What is at work is in the ink of the words and what ended is quiet, so that the eye finds the first group in the list before it reads it.
        if !entry.working() {
            line = line.quiet();
        }
        if let Some(model) = entry.model.as_ref().filter(|_| !narrow && !entry.waits()) {
            line = line.figures(div().id(("subagent-row-model", n)).max_w(px(168.0)).truncate().tooltip(widgets::tip_of(model.clone(), None, theme)).text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(SharedString::from(crate::graphemes::middle(model, 21))));
        }
        let mut ways: Vec<AnyElement> = Vec::new();
        // The card that a press on the item opens: the key of the helper's side view.
        let opens = Some(entry.key.clone());
        line = line.mark(format!("chat-subagent-row-{}", entry.sub));
        if entry.steer {
            let (id, agent) = (entry.sub.clone(), entry.agent.clone());
            ways.push(
                named(
                    thread_card::action(("chat-subagent-steer-btn", n), format!("subagent-steer-{n}"), tr!("Steer"), dim(theme)).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.steer_subagent(id.clone(), agent.clone(), window, cx);
                    })),
                    {
                        let probe = entry.sub.clone();
                        move || format!("chat-subagent-steer-{probe}")
                    },
                )
                .into_any_element(),
            );
        }
        if entry.stop {
            let (id, agent) = (entry.sub.clone(), entry.agent.clone());
            ways.push(
                named(
                    thread_card::action(("chat-subagent-cancel-btn", n), format!("subagent-cancel-{n}"), tr!("Stop"), dim(theme)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.cancel_subagent(id.clone(), agent.clone(), cx);
                    })),
                    {
                        let probe = entry.sub.clone();
                        move || format!("chat-subagent-cancel-{probe}")
                    },
                )
                .into_any_element(),
            );
        }
        let item_group: SharedString = format!("chat-subagent-item-{n}-wrap").into();
        // How long it has been at work, or a question of its own that waits: the last word of the row, where the card's own words end.
        let last: Option<AnyElement> = if entry.waits() {
            Some(figure(tr!("Needs you").into(), legible(theme.warn, theme), thread_card::SIDE).into_any_element())
        } else if let Some(percent) = entry.progress {
            Some(figure(SharedString::from(format!("{percent}%")), dim(theme), thread_card::SIDE).into_any_element())
        } else if entry.phase == Phase::Failed {
            Some(figure(tr!("Failed").into(), legible(theme.danger, theme), thread_card::SIDE).into_any_element())
        } else if entry.phase == Phase::Done && entry.unread {
            Some(figure(tr!("Done").into(), theme.text, thread_card::SIDE).into_any_element())
        } else {
            entry.took.as_ref().map(|took| figure(SharedString::from(took.clone()), dim(theme), thread_card::SIDE).into_any_element())
        };
        if !ways.is_empty() {
            // The ways come over the end of the name while the pointer or the keyboard is on the row, on the row's own wash, and take no room at rest: a row with a `Stop` and a row with none
            // (a subagent of an agent that cannot be stopped) keep their models and their times in the same two columns.
            let group: SharedString = if opens.is_some() { item_group.clone() } else { format!("chat-subagent-item-{n}-row").into() };
            let wash = Seat::Field.hover(theme);
            let over = div()
                .id(SharedString::from(format!("chat-subagent-item-{n}-ways")))
                .track_focus(&self.group_handle(&format!("chat-subagent-ways-{n}"), cx))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(thread_card::CLOSE))
                .pl(px(S2))
                .bg(wash)
                // A helper that has gone quiet shows its Stop without the pointer.
                .opacity(if entry.quiet { 1.0 } else { 0.0 })
                .group_hover(group, |style| style.opacity(1.0))
                .in_focus(|style| style.opacity(1.0))
                .children(ways);
            line = line.over([over.into_any_element()]);
        }
        if let Some(last) = last {
            line = line.shown([last]);
        }
        let first = line.element(Seat::Field, theme, false);
        // A helper that waits says what it asks, where the question that the Thread asks now is its own, and carries what answers it (`helper_answers`); else it says what its phase says.
        let ask = self.helper_ask(entry, cx);
        let words = ask.as_ref().map(|ask| ask.question.clone()).filter(|question| !question.is_empty()).unwrap_or_else(|| entry.says.clone());
        let duplicate = ask.is_none() && (entry.title.trim().eq_ignore_ascii_case(words.trim())
            || (entry.waits() && words == card::phase_words(entry.phase))
            || (entry.phase == Phase::Failed && words == card::phase_words(entry.phase)));
        let says = (!duplicate && !words.is_empty() && !(dense && entry.working() && !entry.waits() && !entry.quiet)).then(|| {
            let ink = if entry.waits() || entry.quiet { legible(theme.warn, theme) } else { dim(theme) };
            let body = div()
                .w_full()
                .min_w_0()
                .truncate()
                .pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP))
                .pb(px(S1))
                .text_size(px(thread_card::FIGURE))
                .text_color(ink)
                .child(SharedString::from(words));
            named(body, move || format!("chat-subagents-says-{n}"))
        });
        // The answers stand in a line under the question, as the quiet words of a card do; a press does what the same button of the Thread's own card does, and does not open the helper's view.
        let answers = ask.filter(|ask| !ask.answers.is_empty()).map(|ask| {
            let buttons: Vec<AnyElement> = ask
                .answers
                .into_iter()
                .enumerate()
                .map(|(at, answer)| {
                    let act = answer.act;
                    let ink = if answer.lead { theme.text } else { dim(theme) };
                    named(
                        thread_card::action(("chat-subagent-answer-btn", n * 8 + at), format!("subagent-answer-{n}-{at}"), answer.label, ink).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.ask_act(act, window, cx);
                            },
                        )),
                        move || format!("chat-subagent-answer-{n}-{at}"),
                    )
                    .into_any_element()
                })
                .collect();
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(thread_card::CLOSE))
                .pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP))
                .pb(px(S1))
                .children(buttons)
        });
        let Some(key) = opens else {
            return div().w_full().flex().flex_col().child(first).children(says).children(answers).into_any_element();
        };
        let row_stop = format!("subagent-row-{}", entry.key);
        let (stop, wash) = (self.stop_handle(&row_stop, cx), Seat::Field.hover(theme));
        let item = div()
            .id(SharedString::from(format!("chat-subagent-item-{n}-wrap")))
            .group(item_group)
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .shaped(Form::Chip)
            .cursor_pointer()
            .map(|item| crate::controls::fade_fill(item, wash))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.open_subagent_view_from_list(key.clone(), window, cx)))
            .child(first)
            .children(says)
            .children(answers);
        crate::controls::key_stop(item, &stop, row_stop, &theme)
            .role(gpui_kit::Role::Button)
            .aria_label(card::header_name(&entry.title, entry.model.as_deref(), &entry.says))
            .into_any_element()
    }

    /// A press on the head of the card shuts the card of the agents.
    pub(super) fn toggle_subagents(&mut self, cx: &mut Context<Self>) {
        self.foot_toggle(foot_row::Slot::Chip(foot_row::Kind::Agents), cx);
    }

    /// `Clear`: the ended ones leave the list, and their cards stay in the Thread.
    pub(super) fn clear_recent(&mut self, cx: &mut Context<Self>) {
        let ended: Vec<String> = self.sub_entries(cx).into_iter().filter(|entry| !entry.working()).map(|entry| entry.key).collect();
        self.subs.cleared.extend(ended);
        self.subs.more = 0;
        cx.notify();
    }

    /// What `Clear` and `Stop all` keep of the list is made to fit the list as it stands now, once a frame: a helper that works again is no more one that was cleared (when it ends again it is
    /// listed again, among the ended), and a `Stop all` that waits for its confirmation is dropped when the set of targets changes, so that the next press is the first of a new one and never
    /// the confirmation of helpers that began after the person was asked.
    pub(super) fn subs_settle(&mut self, cx: &App) {
        // A removed child must not leave an invisible modal capturing Escape.
        if let Some(open) = &self.subs.open {
            let same_thread = self.terminal.read(cx).chat().is_some_and(|log| log.who == open.owner.0 && log.session == open.owner.1);
            if !same_thread || self.view_face(&open.key, cx).is_none() {
                self.subs.open = None;
                forget_named("chat-subagent-view");
            }
        }
        if self.subs.cleared.is_empty() && self.subs.confirming.is_none() {
            return;
        }
        let entries = self.sub_entries(cx);
        self.subs.cleared.retain(|key| !entries.iter().any(|entry| entry.working() && entry.key == *key));
        if let Some(asked) = &self.subs.confirming {
            let targets = entries.iter().filter(|entry| entry.working() && entry.stop);
            if *asked != roster::stop_targets(targets.map(|entry| (entry.key.as_str(), entry.sub.as_str(), entry.agent.as_str()))) {
                self.subs.confirming = None;
            }
        }
    }

    /// `Stop all`: the first press asks (`Confirm`), the second stops every helper that has a Stop, each as its own row would (the agent is asked by its own request).
    pub(super) fn stop_all_listed(&mut self, cx: &mut Context<Self>) {
        let listing = self.sub_listing(cx);
        let stoppable = listing.stoppable();
        let current = roster::stop_targets(stoppable.iter().map(|entry| (entry.key.as_str(), entry.sub.as_str(), entry.agent.as_str())));
        if self.subs.confirming.as_ref() != Some(&current) {
            self.subs.confirming = Some(current);
            cx.notify();
            return;
        }
        self.subs.confirming = None;
        for entry in stoppable {
            self.cancel_subagent(entry.sub.clone(), entry.agent.clone(), cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_details_keep_the_distinguishing_suffix_of_a_long_assignment() {
        let task = format!("{}-final", "a".repeat(150));
        let agent = crate::acp::plan::Subagent { task: task.clone(), ..Default::default() };
        assert_eq!(roster_task(&agent), task);
    }

    fn helper(key: &str, phase: Phase) -> Entry {
        Entry {
            progress: None,
            key: key.to_string(),
            title: key.to_string(),
            model: None,
            phase,
            says: String::new(),
            took: None,
            sub: key.to_string(),
            agent: "explore".to_string(),
            stop: matches!(phase, Phase::Working | Phase::Waiting),
            steer: false,
            unread: false,
            quiet: false,
        }
    }

    fn keys(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.key.as_str()).collect()
    }

    /// Pending answers and failures lead their groups.
    #[test]
    fn a_helper_that_waits_for_the_person_stands_first_and_failures_lead_recent_results() {
        let list = arrange(vec![
            helper("a", Phase::Done),
            helper("b", Phase::Working),
            helper("c", Phase::Failed),
            helper("d", Phase::Waiting),
            helper("e", Phase::Working),
            helper("f", Phase::Stopped),
        ]);
        assert_eq!(keys(&list.active), ["d", "b", "e"], "the one that waits first, the others in the order they began");
        assert_eq!(keys(&list.recent), ["c", "f", "a"], "failure before newer completions");
        assert_eq!((list.working(), list.total()), (3, 6));
        assert!(list.asks() && list.failed());
    }

    /// A helper that was never told to end is not at work, and it is in the second half: whether it works is not known.
    #[test]
    fn a_helper_that_never_said_its_end_is_not_counted_as_at_work() {
        let list = arrange(vec![helper("a", Phase::Unreadable), helper("b", Phase::Working)]);
        assert_eq!(list.working(), 1);
        assert_eq!(keys(&list.recent), ["a"]);
    }

    /// Where the call that began a subagent is over, the subagent is over, whatever the roster went on saying.
    #[test]
    fn one_worker_can_fail_and_recover_while_the_other_keeps_running() {
        let mut row = crate::acp::plan::Subagent::default();
        for status in [AgentStatus::Failed, AgentStatus::Running, AgentStatus::Completed] {
            row.status = status;
            let phase = reported_phase(Phase::Working, Some(&row));
            let list = arrange(vec![helper("first", phase), helper("second", Phase::Working)]);
            assert_eq!(list.total(), 2);
            assert_eq!(list.failed(), status == AgentStatus::Failed);
            assert_eq!(list.working(), if status == AgentStatus::Running { 2 } else { 1 });
            assert!(list.active.iter().any(|entry| entry.key == "second"));
        }
        assert_eq!(reported_phase(Phase::Working, None), Phase::Working);
        assert_eq!(reported_phase(Phase::Failed, Some(&row)), Phase::Failed);
    }

    #[test]
    fn a_subagent_whose_call_is_over_is_over_whatever_the_roster_says() {
        assert_eq!(phase_with_call(Phase::Working, Some(Phase::Failed)), Phase::Failed, "the call failed and the roster never said the end");
        assert_eq!(phase_with_call(Phase::Working, Some(Phase::Done)), Phase::Done);
        assert_eq!(phase_with_call(Phase::Working, Some(Phase::Working)), Phase::Working, "both at work");
        assert_eq!(phase_with_call(Phase::Working, None), Phase::Working, "no call of its own to ask");
        assert_eq!(phase_with_call(Phase::Done, Some(Phase::Failed)), Phase::Done, "the roster's own end stands");
        assert_eq!(phase_with_call(Phase::Waiting, Some(Phase::Stopped)), Phase::Stopped, "a question that waits is ended with its call");
    }

    /// Nothing at all is an empty list: the pill and the card take no room.
    #[test]
    fn no_helper_is_no_list() {
        let list = arrange(Vec::new());
        assert!(list.is_empty());
        assert_eq!((list.working(), list.total(), list.stoppable().len()), (0, 0, 0));
        assert!(!list.asks() && !list.failed());
    }

    /// A result remains reachable until inspected, and a failure until cleared.
    #[test]
    fn the_list_keeps_work_failures_and_unread_results_available() {
        let ended = [helper("a", Phase::Done), helper("b", Phase::Failed)];
        assert!(stands(&ended, true), "the turn goes on: the list says how they came out");
        assert!(stands(&ended, false));
        assert!(!stands(&ended[..1], false));
        let mut result = helper("result", Phase::Done);
        result.unread = true;
        assert!(stands(&[result], false));
        assert!(stands(&[helper("a", Phase::Done), helper("b", Phase::Working)], false), "one is at work still");
        assert!(stands(&[helper("a", Phase::Waiting)], false), "one that waits for the person is at work");
        assert!(!stands(&[helper("a", Phase::Unreadable)], false), "one that never said its end is not at work");
        assert!(!stands(&[], false), "nothing at all");
    }

    #[test]
    fn failures_and_unread_results_are_reachable_before_paging_past_successes() {
        let mut unread = helper("unread", Phase::Done);
        unread.unread = true;
        let mut entries = vec![helper("failure", Phase::Failed), unread];
        entries.extend((0..RECENT_FIRST).map(|i| helper(&i.to_string(), Phase::Done)));
        let list = arrange(entries);
        assert!(list.shown_recent(0).iter().any(|entry| entry.phase == Phase::Failed));
        assert!(list.shown_recent(0).iter().any(|entry| entry.unread));
    }

    /// Five of the ended ones show at first, and each press of `Show more` adds eight; the press offers no more than is left, and nothing when all show.
    #[test]
    fn the_ended_ones_show_five_and_then_eight_more() {
        let list = arrange((0..20).map(|n| helper(&format!("h{n}"), Phase::Done)).collect());
        assert_eq!(list.shown_recent(0).len(), 5);
        assert_eq!(list.next_page(0), 8);
        assert_eq!(list.shown_recent(8).len(), 13);
        assert_eq!(list.next_page(8), 7, "seven are left after thirteen show, fewer than a page");
        assert_eq!(list.shown_recent(16).len(), 20);
        assert_eq!(list.next_page(16), 0);
        let few = arrange((0..3).map(|n| helper(&format!("h{n}"), Phase::Done)).collect());
        assert_eq!((few.shown_recent(0).len(), few.next_page(0)), (3, 0));
    }

    /// `Stop all` stops what has a Stop and nothing else: a helper whose agent takes no stop of it is not in its set.
    #[test]
    fn stop_all_is_for_the_rows_that_have_a_stop() {
        let mut free = helper("a", Phase::Working);
        free.stop = false;
        let list = arrange(vec![free, helper("b", Phase::Working), helper("c", Phase::Done)]);
        assert_eq!(list.stoppable().iter().map(|entry| entry.key.as_str()).collect::<Vec<_>>(), ["b"]);
    }

    /// The roster's word for a helper that no card stands for becomes the phase that a card would have, and a stop that this window sent is what it is.
    #[test]
    fn the_rosters_word_becomes_the_phase_of_a_card() {
        for (status, phase) in [
            (AgentStatus::Pending, Phase::Working),
            (AgentStatus::Running, Phase::Working),
            (AgentStatus::Completed, Phase::Done),
            (AgentStatus::Failed, Phase::Failed),
            (AgentStatus::Aborted, Phase::Stopped),
        ] {
            assert_eq!(phase_of_roster(&status, false), phase);
        }
        assert_eq!(phase_of_roster(&AgentStatus::Running, true), Phase::Stopped);
    }
}

//! A subagent that an agent runs by itself, as ONE card from the first one (his A1061a, 2026-11-22: «я про агентов которые идут нативно у агента. у курсора же ты
//! тоже должен был все это посмотреть!»). Cursor shows each of them as a card of its own and never groups them; the group card that stood here before (b2057: three
//! helpers or more in one card) was an agent's idea and is gone, so the first helper of a Thread is a card and so is the sixth.
//!
//! The card is read from Cursor's own (names and numbers, never its text): a mark in a slot of 20 points, the title, and under it ONE status line that says what the
//! subagent does now; a model label after the title with a hover; the actions that show when the pointer is on the card (`Stop`, `Transcript`); the subagents that this
//! one started as rows under it; and the card opens to the steps of the subagent. The mark is a dot of 6 points for every state, in the ink of the words while it works and for the rest:
//! one that is done and was not opened yet is the colour of the `done` token (Cursor's `doneUnread`), a failure is the `danger` one, a wait for an answer the `waiting` one.
//! The status line is held for `Dur::HOLD` before it rolls to the next words (`motion::Rolling`) and shimmers while the subagent works. A subagent that is done has none: its
//! mark says it, and a word that repeats the mark (`Completed` under each of six) is a second way of saying one thing. The mark is ONE size for every state, the dot, and the kind
//! of subagent after the title is said only where the cards of the turn are not all of one kind (`shows_kind`).
//!
//! What it says is read, not guessed. How a subagent stands is its call's state as the tree reads it (`Phase::of`); the line says, in the order of Cursor's chain, what
//! the agent itself said it was at (omp's `stage` and `intent` in the roster), else the step of the subagent that is at work, else `Planning next moves`; the words of an
//! agent come through its dialect, which has already made them the rows that `doing_now` reads (`acp::dialect`). What Cursor has and none of our agents can send is left out
//! (a completed subtitle, `Already running`, a button that answers a permission: the ask's own card does that).

use super::rich::{self, begins_a_helper};
use super::thread_card;
use super::*;
use crate::chat_tools as tools;
use crate::design::{Form, Lit, Shaped};

/// The width of the room of the mark, before the title: Cursor's slot of the indicator, 20 points.
const SLOT: f32 = 20.0;
/// The size of the dot that says how a subagent ended: Cursor's, 6 points.
const DOT: f32 = 6.0;
/// The most that the title of a card is, in chars cut at a whole cluster (the box cuts it again where the pane has less room).
const TITLE_MOST: usize = 80;
/// The most that the status line is, in chars cut at a whole cluster: a bound against a huge text only.
const SAYS_MOST: usize = 160;

// ---- how a subagent stands -------------------------------------------------------------------------------------------------

/// How a subagent stands, read from its call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Working,
    /// At work, and a question of its own waits for an answer (a permission about one of its calls).
    Waiting,
    Done,
    Failed,
    /// Stopped: the turn's Stop ended it, or this window sent the stop of that subagent.
    Stopped,
    /// A call that is at work in what a session told again, and was never told to end: whether it works is not known, and a guess would be a lie either way.
    Unreadable,
}

impl Phase {
    /// `state` is the call's state as the tree reads it (`Tree::state`), `told_again` whether the call was told again from a session's history, `stopped` whether this
    /// window sent the stop of that subagent, and `asking` whether a question of its own waits for an answer.
    pub(super) fn of(state: ToolState, told_again: bool, stopped: bool, asking: bool) -> Phase {
        match state {
            ToolState::Running if stopped => Phase::Stopped,
            ToolState::Running if told_again => Phase::Unreadable,
            ToolState::Running if asking => Phase::Waiting,
            ToolState::Running => Phase::Working,
            ToolState::Done => Phase::Done,
            ToolState::Failed => Phase::Failed,
            ToolState::Stopped => Phase::Stopped,
        }
    }

    /// Whether it is at an end, which is what its facts say as a whole (`Glance::facts_words`).
    pub(super) fn is_over(self) -> bool {
        matches!(self, Phase::Done | Phase::Failed | Phase::Stopped)
    }
}

/// The mark in front of the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// The dots that turn.
    Running,
    Waiting,
    Done,
    /// Done while this window drew it, and not opened since: Cursor's `doneUnread`.
    Unread,
    Failed,
    Stopped,
    Unknown,
}

impl Mark {
    pub(super) fn of(phase: Phase, unread: bool) -> Mark {
        match phase {
            Phase::Working => Mark::Running,
            Phase::Waiting => Mark::Waiting,
            Phase::Done if unread => Mark::Unread,
            Phase::Done => Mark::Done,
            Phase::Failed => Mark::Failed,
            Phase::Stopped => Mark::Stopped,
            Phase::Unreadable => Mark::Unknown,
        }
    }

    /// What a script reads the mark by, in the name of its box.
    pub(super) fn slug(self) -> &'static str {
        match self {
            Mark::Running => "running",
            Mark::Waiting => "waiting",
            Mark::Done => "done",
            Mark::Unread => "unread",
            Mark::Failed => "failed",
            Mark::Stopped => "stopped",
            Mark::Unknown => "unknown",
        }
    }
}

/// Whether a card that is done is still unread: it ended while this window had it (a call that was told again from a session's history never did), and the person has
/// not opened it since.
pub(super) fn unread(phase: Phase, told_again: bool, seen: bool) -> bool {
    phase == Phase::Done && !told_again && !seen
}

// ---- what it says ----------------------------------------------------------------------------------------------------------

/// The ink of the status line: the quiet one, and the one that a word of a state takes (`warn`, never the dot's token).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Quiet,
    Warn,
}

/// The status line of a card: its words, their ink, and whether it shimmers (the subagent is at work).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Status {
    pub words: String,
    pub ink: Ink,
    pub moving: bool,
}

/// What the line says of a subagent at work that has said nothing yet: Cursor's own words for it.
pub(super) fn nothing_yet() -> &'static str {
    tr!("Planning next moves")
}

/// What the line says of a subagent that is not at work, or waits: one word for each state, whatever else is known.
pub(super) fn phase_words(phase: Phase) -> &'static str {
    match phase {
        Phase::Working => nothing_yet(),
        Phase::Waiting => tr!("Waiting for approval"),
        // The mark says it (the dot of a card that is done), and the card has no line for it: `status_of` leaves the words empty.
        Phase::Done => "",
        Phase::Failed => tr!("Stopped with error"),
        Phase::Stopped => tr!("Stopped"),
        Phase::Unreadable => tr!("Status unavailable"),
    }
}

/// The first line of some words, trimmed and cut at a whole cluster; none where there is nothing in them.
fn one_line(words: Option<&str>) -> Option<String> {
    let line = words?.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(crate::graphemes::head(line, SAYS_MOST).to_string())
}

/// The status line, in the order of Cursor's: at work, what the agent says it is at (`says`), else the step that is at work (`doing`), else `nothing_yet`; a question that
/// waits is said as that; done, stopped and unreadable are one word each; a failure says why where the subagent printed why (`why`), else that it stopped with an error.
pub(super) fn status_of(phase: Phase, says: Option<&str>, doing: Option<&str>, why: Option<&str>) -> Status {
    let words = match phase {
        Phase::Working => one_line(says).or_else(|| one_line(doing)).unwrap_or_else(|| nothing_yet().to_string()),
        Phase::Failed => one_line(why).unwrap_or_else(|| phase_words(phase).to_string()),
        _ => phase_words(phase).to_string(),
    };
    Status { words, ink: if phase == Phase::Waiting { Ink::Warn } else { Ink::Quiet }, moving: phase == Phase::Working }
}

/// Whether the status line of a helper at work is no word of the agent's own (`says`): it is the call that is at work, or that there is none yet (`status_of`), which is what the strip of an open card shows.
pub(super) fn says_nothing(phase: Phase, says: Option<&str>) -> bool {
    phase == Phase::Working && one_line(says).is_none()
}

/// How the subagents of one run stand, counted: at work (one that waits for an answer is at work), done, failed and stopped (what was never told to end is not at work either).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Standing {
    pub working: u32,
    pub done: u32,
    pub failed: u32,
    pub stopped: u32,
}

impl Standing {
    /// One more subagent that stands as `phase` says.
    pub(super) fn note(&mut self, phase: Phase) {
        let count = match phase {
            Phase::Working | Phase::Waiting => &mut self.working,
            Phase::Done => &mut self.done,
            Phase::Failed => &mut self.failed,
            Phase::Stopped | Phase::Unreadable => &mut self.stopped,
        };
        *count = count.saturating_add(1);
    }

    /// How many there are.
    pub(super) fn total(self) -> u32 {
        [self.working, self.done, self.failed, self.stopped].iter().fold(0u32, |sum, n| sum.saturating_add(*n))
    }

    /// What the head of a run of subagents says where the words of the line (`Starting 6 agents`, `Started 6 agents`) would not be true: how many stand each way where they
    /// differ (`2 working, 3 done, 1 failed`), and that all of them failed or were stopped where they did (`6 agents failed`). None where they are all at work or all done, which the
    /// verb of the line says, and for none at all.
    pub(super) fn words(self) -> Option<String> {
        let kinds: Vec<(u32, Phase)> = [(self.working, Phase::Working), (self.done, Phase::Done), (self.failed, Phase::Failed), (self.stopped, Phase::Stopped)]
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .collect();
        match kinds.as_slice() {
            [] | [(_, Phase::Working | Phase::Done)] => None,
            [(count, Phase::Failed)] => Some(tr_n!(*count, "{n} agent failed", "{n} agents failed")),
            [(count, _)] => Some(tr_n!(*count, "{n} agent stopped", "{n} agents stopped")),
            many => Some(many.iter().map(|(count, phase)| part_words(*count, *phase)).collect::<Vec<_>>().join(", ")),
        }
    }
}

/// One part of the head's count: `2 working`, `3 done`, `1 failed`, `1 stopped`.
fn part_words(count: u32, phase: Phase) -> String {
    match phase {
        Phase::Working | Phase::Waiting => tr_f!("{n} working", n = count),
        Phase::Done => tr_f!("{n} done", n = count),
        Phase::Failed => tr_n!(count, "{n} failed", "{n} failed"),
        Phase::Stopped | Phase::Unreadable => tr_n!(count, "{n} stopped", "{n} stopped"),
    }
}

/// What a subagent was sent to do, as its title: the words of its call, else the first line of what it was given to do (`assigned`), else `Subagent`. Cut to `TITLE_MOST`.
pub(super) fn title_of(call_title: &str, assigned: Option<&str>) -> String {
    let words = rich::delegated_title(call_title).or_else(|| one_line(assigned)).unwrap_or_else(|| tr!("Subagent").to_string());
    crate::graphemes::head(&words, TITLE_MOST).to_string()
}

/// What a reader hears for the header of a card: its title, the kind or model where the card shows one, and how the helper stands. A person who looks gets the last from the dot and the
/// line under the title; a card that is done has no words in that line (`phase_words`), so the name says so.
pub(super) fn header_name(title: &str, model: Option<&str>, status: &str) -> String {
    let status = if status.is_empty() { tr!("Done") } else { status };
    [Some(title), model, Some(status)].into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ")
}

/// Whether the kind of subagent (`Explore`, `general-purpose`) is worth saying after the title of the card at `ix`: it is where the cards of its turn are not all of one kind (it tells them
/// apart) and where the card is the only one (it is all that is known of what the card is). Six cards that all say `general-purpose` say nothing by it.
pub(super) fn shows_kind(items: &[Item], ix: usize, kind: Option<&str>) -> bool {
    let key = |kind: Option<&str>| kind.map(|kind| kind.trim().to_lowercase());
    let from = items[..ix.min(items.len())].iter().rposition(|item| matches!(item, Item::User { .. })).map_or(0, |at| at + 1);
    let to = items.iter().skip(ix + 1).position(|item| matches!(item, Item::User { .. })).map_or(items.len(), |at| ix + 1 + at);
    let (mut cards, mut differs) = (0usize, false);
    for item in items.get(from..to).unwrap_or(&[]) {
        if let Item::Tool(tool) = item
            && is_a_card_call(tool)
        {
            cards += 1;
            differs |= key(tool.agent.as_deref()) != key(kind);
        }
    }
    cards < 2 || differs
}

impl ChatView {
    /// How the subagents that the run `ix..ix + count` began stand, as the words of the run's head where `phrase` (`Starting 6 agents`) would not be true of them: three that are done,
    /// one that failed and two at work are `2 working, 3 done, 1 failed` (`Standing::words`). None for a line that is not led by the agents, and where the count of the line is not the
    /// count of the cards (a call that the line does not count).
    pub(super) fn helpers_standing(&self, log: &crate::chat::ChatLog, ix: usize, count: usize, phrase: &crate::activity::Phrase, counted_out: impl Fn(usize) -> bool) -> Option<String> {
        if phrase.agents == 0 {
            return None;
        }
        let mut standing = Standing::default();
        for at in ix..(ix + count).min(log.items.len()) {
            let Item::Tool(tool) = &log.items[at] else { continue };
            if counted_out(at) || !is_a_card_call(tool) {
                continue;
            }
            let state = lifecycle_state(&log.items, &self.tree, at, self.tree.state(&log.items, at));
            let sub = child_id(log, tool);
            let asking = state == ToolState::Running && asks_here(&log.items, &self.tree, at);
            let phase = Phase::of(state, at < log.history, self.cancelled_subagents.contains(sub), asking);
            standing.note(super::subagent_list::reported_phase(phase, roster_for(log, tool)));
        }
        standing.words().filter(|_| standing.total() == phrase.agents)
    }
}

impl ChatView {
    /// How long the helper whose card is at `ix` has been at work, or was, as its row and its panel say it (`helper_time`): none for a card that was never seen at work (a Thread
    /// that was taken up again), which says nothing of its time. `phase` is how the card stands as the window shows it.
    pub(super) fn helper_took(&self, ix: usize, phase: Phase) -> Option<Duration> {
        let card = self.took.get(&ix)?;
        let steps: Vec<Took> = self.tree.steps(ix).iter().filter_map(|step| self.took.get(step).copied()).collect();
        Some(helper_time(card, &steps, matches!(phase, Phase::Working | Phase::Waiting), Instant::now()))
    }
}

/// What the time of a helper says, from the clock of its card (`Took`: from when the card was seen at work to when it was seen done, less the waits for a yes), the clocks of the
/// steps under it, and how its row stands now. Two things that the card's own call does not know are mended here:
/// - A row that says `Working` counts, whatever the call says: the call that starts a helper may end at once while the helper goes on (a spawn that Codex ends as soon as the child
///   has started; a child that is set to work again in the same card), and a clock that stopped there would stand still under a row that says the helper works.
/// - A call that ended while the helper kept going (Claude Code's background `Agent` call ends at once, "launched", and the helper's steps come after it) is timed to the end of
///   the last step that ended after it, and not to the one second of the launch. An open step is left out, so that a step whose end never came makes no time that grows for ever.
///
/// A helper that stands as over keeps the time it had: the end of its turn closed what was open (`view_draft`), and nothing here lets it grow.
pub(super) fn helper_time(card: &Took, steps: &[Took], at_work: bool, now: Instant) -> Duration {
    #[cfg(feature = "offscreen")]
    if widgets::deterministic_clock() {
        // A golden picture is the same every time, as for the other tools (`Took::how_long`).
        return widgets::Dur::SLOW;
    }
    if at_work {
        return Took { took: None, ..*card }.at_work(now);
    }
    let Some(closed) = card.took else { return card.at_work(now) };
    let ended = card.began + card.waited + closed;
    let last = steps.iter().filter_map(|step| step.took.map(|took| step.began + step.waited + took)).max();
    match last {
        Some(last) if last > ended => last.saturating_duration_since(card.began).saturating_sub(card.waited),
        _ => closed,
    }
}

/// How long a helper that is at work goes without a word before its row says so (`quiet_words`) and shows its Stop. A call that stays open for ever keeps the Thread's own silence
/// excused (`acp::engine::waits`: a call that is open is a reason to be quiet), so nothing else would tell a person that a helper has gone quiet.
pub(super) const QUIET_AFTER: Duration = Duration::from_secs(10 * 60);

/// What lies under the card of a helper at one look: the calls under it at any depth (its words are calls of their own kind), how many of them are open, and how much they printed. Any of
/// the three differs from the look before when the helper began a call, ended one, printed a line or went on with a line: that is what a word of it is. The clocks of `Took` would
/// miss a call that began and ended between two looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    calls: usize,
    open: usize,
    printed: usize,
}

/// How much a detail of a call printed: the bytes of a line, or how many lines the detail stands for where it stands for some.
fn printed_by(detail: &Detail) -> usize {
    match detail {
        Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => text.len(),
        Detail::Skip(count) | Detail::More(count) | Detail::Left(count) => *count,
        _ => 0,
    }
}

/// What lies under the card at `ix` (`Held`).
pub(super) fn held_under(items: &[Item], tree: &tools::Tree, ix: usize) -> Held {
    let mut held = Held::default();
    let mut left = tree.steps(ix).to_vec();
    while let Some(step) = left.pop() {
        held.calls += 1;
        // A bound on how many calls are walked, so that a tree that was cut wrong cannot make a look long.
        if held.calls > 2000 {
            break;
        }
        if let Some(Item::Tool(tool)) = items.get(step) {
            held.open += usize::from(tool.state == ToolState::Running);
            held.printed += tool.details.iter().chain(&tool.whole).map(printed_by).sum::<usize>();
        }
        left.extend_from_slice(tree.steps(step));
    }
    held
}

/// What a helper's card held at the last look that differed from the look before, and when that look was: the helper's last word as the window knows it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spoke {
    /// Which call it is (`Took::id`), so that a card that took the place of another does not lend its silence.
    pub(super) id: u64,
    pub(super) held: Held,
    pub(super) at: Instant,
}

/// Takes a look at the cards of the helpers that have a clock (`took`): a card whose `Held` differs from the one that was seen, or that is seen for the first time, spoke at `now`.
pub(super) fn note_words(spoke: &mut HashMap<usize, Spoke>, items: &[Item], tree: &tools::Tree, took: &HashMap<usize, Took>, now: Instant) {
    spoke.retain(|at, last| took.get(at).is_some_and(|seen| seen.id == last.id));
    for (at, seen) in took {
        let Some(Item::Tool(tool)) = items.get(*at) else { continue };
        if !is_a_card_call(tool) {
            continue;
        }
        let held = held_under(items, tree, *at);
        match spoke.get_mut(at) {
            Some(last) if last.held == held => {}
            Some(last) => {
                last.held = held;
                last.at = now;
            }
            None => {
                spoke.insert(*at, Spoke { id: seen.id, held, at: now });
            }
        }
    }
}

/// How long a helper has gone without a word by `now`, where that is as long as `QUIET_AFTER`.
pub(super) fn quiet_of(last: &Spoke, now: Instant) -> Option<Duration> {
    Some(now.saturating_duration_since(last.at)).filter(|quiet| *quiet >= QUIET_AFTER)
}

/// What a row says of a helper that has gone quiet: for how long, as the window says a span (`Quiet for 10m`).
pub(super) fn quiet_words(quiet: Duration) -> String {
    tr_f!("Quiet for {span}", span = crate::elapsed::span(quiet.as_secs()))
}

impl ChatView {
    /// How long the helper whose card is at `ix` has gone without a word, where that is as long as `QUIET_AFTER` and the helper is at work. None for a helper in any other state (one that
    /// waits for an answer is waited for, and says so), and for a card that was never seen at work in this window: a Thread that was taken up again has no clock to count a silence by.
    pub(super) fn helper_quiet(&self, ix: usize, phase: Phase) -> Option<Duration> {
        let last = self.helper_spoke.get(&ix).filter(|_| phase == Phase::Working)?;
        quiet_of(last, Instant::now())
    }
}

/// What the hover over the model label of a card says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Hover {
    /// The model as the agent names it (`provider/id`).
    pub model: String,
    /// The kind of subagent, where that tells something.
    pub kind: Option<String>,
}

/// The muted label after the title: the model where the agent told one (its short name, after the last `/`), with a hover; else the kind of subagent where it tells something that
/// the title does not, with no hover (there is nothing more to say of it). Cursor has a button `Edit` in its hover for a model that can be changed; no agent of ours lets the
/// model of a running subagent be changed, so there is none here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ModelLine {
    pub label: String,
    pub hover: Option<Hover>,
}

/// The label of a subagent of `kind` that runs `model`, in the Thread of the agent `own`, under `title`.
pub(super) fn model_line(kind: Option<&str>, model: Option<&str>, own: &str, title: &str) -> Option<ModelLine> {
    let kind = kind.map(str::trim).filter(|kind| rich::tells(kind, own));
    let model = model.map(str::trim).filter(|model| !model.is_empty());
    match model {
        Some(model) => {
            let short = crate::pricing::short_name(model);
            let label = if short.is_empty() { model } else { short.as_str() };
            if identity::repeated(title, label) || identity::repeated(title, model) {
                return None;
            }
            Some(ModelLine {
                label: label.to_string(),
                hover: Some(Hover { model: model.to_string(), kind: kind.map(str::to_string) }),
            })
        }
        None => kind.filter(|kind| !title.to_lowercase().contains(&kind.to_lowercase())).map(|kind| ModelLine { label: kind.to_string(), hover: None }),
    }
}

// ---- what is in a card -----------------------------------------------------------------------------------------------------

/// Whether a call began a subagent of its own, as a card: not one of the stages that an adapter tells of a child (`Start subagent NAME`), which are rows of the card that spawned it.
pub(super) fn is_a_card_call(tool: &Tool) -> bool {
    begins_a_helper(tool) && crate::acp::stage_of(&tool.title).is_none()
}

pub(super) mod identity;

/// Prefer the engine's exact session id before resolving a task's qualified call.
pub(super) fn roster_for<'a>(log: &'a crate::chat::ChatLog, tool: &Tool) -> Option<&'a crate::acp::plan::Subagent> {
    log.subagents.iter().find(|row| row.id == tool.id).or_else(|| {
        log.subagents.iter().find(|row| identity::matches_child(&tool.id, &row.id, row.parent_call.as_deref()))
    })
}

pub(super) fn child_id<'a>(log: &'a crate::chat::ChatLog, tool: &'a Tool) -> &'a str {
    if let Some(row) = roster_for(log, tool) {
        return &row.id;
    }
    let short = sub_of(tool);
    // A qualified call with the same suffix under a different parent has no
    // authority over this roster row, even before its own update arrives.
    if log.subagents.iter().any(|row| row.id == short) { &tool.id } else { short }
}

pub(super) fn sub_of(tool: &Tool) -> &str {
    if tool.id.contains(":subagent:") {
        return &tool.id;
    }
    tool.id.rsplit_once(':').map_or(tool.id.as_str(), |(_, sub)| sub)
}

/// The steps of a subagent split in two: the ones that began a subagent of their own (they are rows under the header) and the rest (they are what the card opens to).
pub(super) fn split_steps(items: &[Item], steps: &[usize]) -> (Vec<usize>, Vec<usize>) {
    steps.iter().copied().partition(|at| matches!(items.get(*at), Some(Item::Tool(tool)) if is_a_card_call(tool)))
}

// ---- the strip that the card opens to ---------------------------------------------------------------------------------------

/// The most calls that the strip of a helper in the Thread shows: its last ones, which are what it came to. The side view of the helper (`subagent_view`) is where all of them are read.
pub(super) const STRIP_CALLS: usize = 10;
/// The most lines of its answer that the strip shows: its last ones.
pub(super) const STRIP_LINES: usize = 12;

/// What the card of a helper opens to in the Thread: ONE strip under its head, with the last of its calls (and what the helper said where it came), and its answer, which is what its call printed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Strip {
    /// The rows that are drawn, as they came.
    pub steps: Vec<usize>,
    /// How many calls came before them and are not drawn.
    pub earlier: usize,
    /// The lines of the answer that are drawn.
    pub answer: Vec<Detail>,
    /// Where the answer was cut: how many of its last lines are drawn. The strip says so, plainly, and where the rest is.
    pub answer_cut: Option<usize>,
}

/// What the strip of a helper shows, from its calls (`steps`, as `split_steps` left them) and its answer. A helper that failed says why in its head (`why`, the first line of its answer): an answer
/// that is that one line is said already, and the strip does not say it again.
pub(super) fn strip_of(items: &[Item], steps: &[usize], answer: &[Detail], why: Option<&str>) -> Strip {
    let (all, _) = rich::shown_steps_to(items, steps, usize::MAX);
    let is_call = |at: &usize| matches!(items.get(*at), Some(Item::Tool(tool)) if !tools::is_words(&tool.kind));
    let earlier = all.iter().filter(|at| is_call(at)).count().saturating_sub(STRIP_CALLS);
    // The strip begins at the first call that it shows: what came before it, the words of the helper too, is in its side view.
    let from = if earlier == 0 { 0 } else { all.iter().enumerate().filter(|(_, at)| is_call(at)).nth(earlier).map_or(0, |(place, _)| place) };
    let said = matches!(answer, [Detail::Output(text)] if why.is_some_and(|why| tools::strip_ansi(text).trim() == why));
    // What was kept of a long answer is its first lines and its last, with a mark where the lines between them were left out (`Detail::Left`): the strip shows the last lines, so what stands
    // before the mark is not drawn, and what it says is how many lines of the end it shows.
    let marked = answer.iter().rposition(|line| matches!(line, Detail::Left(_)));
    let end = marked.map_or(answer, |at| &answer[at + 1..]);
    let lines: Vec<Detail> = if said { Vec::new() } else { end.iter().filter(|line| matches!(line, Detail::Output(_))).cloned().collect() };
    let too_long = lines.len() > STRIP_LINES;
    let lines = if too_long { lines[lines.len() - STRIP_LINES..].to_vec() } else { lines };
    let answer_cut = (!lines.is_empty() && (marked.is_some() || too_long)).then_some(lines.len());
    Strip { steps: all[from..].to_vec(), earlier, answer: lines, answer_cut }
}

/// What the strip says over its calls where some came before them: how many.
pub(super) fn earlier_words(count: usize) -> String {
    tr_n!(count, "{count} earlier call", "{count} earlier calls", count = crate::diff::thousands(count))
}

/// What the strip says under its answer where it shows only the last lines of it, and where to read the rest.
pub(super) fn cut_words(lines: usize) -> String {
    tr_n!(lines, "Showing the last {n} line; open the helper's pane for the rest", "Showing the last {n} lines; open the helper's pane for the rest", n = lines)
}

/// How a subagent stands when its call has ended. Codex's adapter ends the call `spawnAgent` as soon as the child is started, and tells the life of the child as calls of its
/// stages, which are steps of that call (`Tree::of`): so a spawn that ended is at work while its child is. A completion ends it, as that call came to; a stage that is at work, or a
/// start that no completion followed in a turn that is not over, says that it works still; an interruption stops it; and a call with no stages is as it was.
pub(super) fn lifecycle_state(items: &[Item], tree: &tools::Tree, at: usize, own: ToolState) -> ToolState {
    use crate::acp::Stage;
    // A call that failed or was cut short ended what it began: a subagent under it that nothing told the end of (OpenCode's roster never hears how its `task` failed) is over as the call
    // is. One under a call that ended well may go on (a subagent started in the background), so that stays as it was said.
    if own == ToolState::Running
        && let Some(parent) = tree.parent(at)
        && matches!(tree.state(items, parent), ToolState::Failed | ToolState::Stopped)
    {
        return tree.state(items, parent);
    }
    if own != ToolState::Done {
        return own;
    }
    let stages: Vec<(Stage, ToolState)> = tree
        .steps(at)
        .iter()
        .filter_map(|step| match items.get(*step) {
            Some(Item::Tool(tool)) => crate::acp::stage_of(&tool.title).map(|(stage, _)| (stage, tree.state(items, *step))),
            _ => None,
        })
        .collect();
    let Some((last, _)) = stages.last().copied() else { return own };
    if let Some((_, state)) = stages.iter().rev().find(|(stage, _)| *stage == Stage::Completed) {
        return *state;
    }
    if stages.iter().any(|(_, state)| *state == ToolState::Running) {
        return ToolState::Running;
    }
    if last == Stage::Interrupted {
        return ToolState::Stopped;
    }
    if stages.iter().any(|(_, state)| *state == ToolState::Failed) {
        return ToolState::Failed;
    }
    if stages.iter().any(|(_, state)| *state == ToolState::Stopped) {
        return ToolState::Stopped;
    }
    if tree.is_over(at) { own } else { ToolState::Running }
}

/// The ids of the subagent's own card at `at` and of every call under it, at any depth of the calls under it. Nothing where `at` is not a call.
fn ids_under<'a>(items: &'a [Item], tree: &tools::Tree, at: usize) -> Vec<&'a str> {
    let Some(Item::Tool(card)) = items.get(at) else { return Vec::new() };
    let mut ids: Vec<&str> = vec![card.id.as_str()];
    let mut left = tree.steps(at).to_vec();
    // A bound on how many calls are walked, so that a tree that was cut wrong cannot make a frame long.
    let mut walked = 0;
    while let Some(step) = left.pop() {
        walked += 1;
        if walked > 2000 {
            break;
        }
        if let Some(Item::Tool(tool)) = items.get(step) {
            ids.push(tool.id.as_str());
            left.extend_from_slice(tree.steps(step));
        }
    }
    ids
}

/// Whether a question that nobody has answered is about the subagent at `at` or one of its calls, at any depth of the calls under it.
pub(super) fn asks_here(items: &[Item], tree: &tools::Tree, at: usize) -> bool {
    let ids = ids_under(items, tree, at);
    items.iter().any(|item| matches!(item, Item::Ask(ask) if ask.answer.is_none() && ask.call().is_some_and(|call| ids.contains(&call))))
}

/// Whether the call `call` is the subagent's own card at `at` or one of the calls under it: which helper a question belongs to, where several of them may be asking.
pub(super) fn is_under(items: &[Item], tree: &tools::Tree, at: usize, call: &str) -> bool {
    ids_under(items, tree, at).contains(&call)
}

/// What the subagent at `at` does now, in the Thread of the agent `own`: the last of its own steps that is at work, in the words of that call's row (`Reading src/parse.rs`, or
/// `Starting subagent Ada` for a stage that an adapter tells). A step that began a subagent of its own has a row of its own, and is not what this one does.
pub(super) fn doing_now(items: &[Item], tree: &tools::Tree, at: usize, own: &str) -> Option<String> {
    tree.steps(at).iter().rev().find_map(|step| match items.get(*step) {
        Some(Item::Tool(child)) if !tools::is_words(&child.kind) && !is_a_card_call(child) && tree.state(items, *step) == ToolState::Running => {
            if let Some(stage) = rich::stage_line(child, own) {
                return Some(stage);
            }
            let (verb, said) = tools::words(child, ToolState::Running);
            Some(if said.is_empty() { verb } else { format!("{verb} {said}") })
        }
        _ => None,
    })
}

/// What builds a hover card for the label of the model: the two shapes of it (the kind over the model, or the model alone) are different closures.
type Tip = Box<dyn Fn(&mut Window, &mut App) -> gpui_kit::AnyView>;

/// A card, as the window reads it for one frame.
pub(super) struct Read {
    pub(super) phase: Phase,
    pub(super) mark: Mark,
    pub(super) title: String,
    pub(super) model: Option<ModelLine>,
    pub(super) status: Status,
    /// The facts of its record (omp's): one line at the top of what the card opens to.
    pub(super) facts: Option<String>,
    /// The id by which the agent knows the subagent where it takes a stop of each (`PARENT:SUBAGENT`), or the call's own id.
    pub(super) sub: String,
    pub(super) nested: Vec<usize>,
    /// What the card opens to in the Thread (`Strip`).
    pub(super) strip: Strip,
    pub(super) family: tools::Family,
    pub(super) lines: Vec<Detail>,
    pub(super) stop: bool,
    pub(super) transcript: bool,
    /// Whether the helper has gone quiet (`QUIET_AFTER`): the status line says for how long, and the Stop, where there is one, is shown and not only on hover.
    pub(super) quiet: bool,
    /// Whether the status line only says which call is at work, or that there is none yet: what the open strip shows as its last row, or as `Working\u{2026}`, so that the open card says it once.
    pub(super) status_is_the_call: bool,
}

impl Read {
    /// Whether the card has anything to open to.
    fn opens(&self) -> bool {
        !self.strip.steps.is_empty() || !self.strip.answer.is_empty() || self.family.calls > 0 || self.facts.is_some() || matches!(self.phase, Phase::Working | Phase::Waiting)
    }
}

/// The call that begins a subagent and the state it is in, at the place `at`.
pub(super) fn call_at(view: &WeakEntity<ChatView>, at: usize, cx: &App) -> Option<(Tool, ToolState)> {
    view.read_with(cx, |this, cx| {
        let log = this.terminal.read(cx).chat()?;
        match log.items.get(at) {
            Some(Item::Tool(tool)) => Some((tool.clone(), this.tree.state(&log.items, at))),
            _ => None,
        }
    })
    .ok()
    .flatten()
}

/// The card at `ix` as the window reads it now: how it stands, what it says, and what it opens to. The card of the Thread and the side view of it (`subagent_view`) are drawn from it.
pub(super) fn read_card(this: &ChatView, tool: &Tool, ix: usize, state: ToolState, cx: &App) -> Option<Read> {
    let log = this.terminal.read(cx).chat()?;
    let sub = child_id(log, tool).to_string();
    let own = log.author_of(ix);
    let state = lifecycle_state(&log.items, &this.tree, ix, state);
    let asking = state == ToolState::Running && asks_here(&log.items, &this.tree, ix);
    let phase = Phase::of(state, ix < log.history, this.cancelled_subagents.contains(&sub), asking);
    let roster = roster_for(log, tool);
    let phase = super::subagent_list::reported_phase(phase, roster);
    let all_steps = this.tree.steps(ix);
    let (nested, rest) = split_steps(&log.items, all_steps);
    // omp's cards are `CALL:NAME` and its roster says `NAME`; Codex's card is the child's session and its roster says the same whole id.
    let glance = roster.and_then(|row| row.glance.as_ref());
    // What the agent says it is at is its own word for it: the step it names, else what it meant to do with its last tool. Only while it works.
    let says = (phase == Phase::Working).then(|| glance.and_then(|glance| glance.stage.clone().or_else(|| glance.intent.clone()))).flatten();
    let doing = matches!(phase, Phase::Working).then(|| doing_now(&log.items, &this.tree, ix, own)).flatten();
    let why = (phase == Phase::Failed).then(|| rich::why_of(&tool.details)).flatten();
    let strip = strip_of(&log.items, &rest, lines_of(&tool.details), why.as_deref());
    let title = title_of(&tool.title, log.assigned.get(&tool.id).map(String::as_str));
    let model = model_line(tool.agent.as_deref(), glance.and_then(|glance| glance.model.as_deref()), own, &title)
        .filter(|line| line.hover.is_some() || shows_kind(&log.items, ix, tool.agent.as_deref()));
    // The chip reads a file that the agent keeps of a helper that is over (omp's, or Claude Code's: `Event::ReadsHelpers`), so it needs an agent that has the file, a card with
    // none of those words, and the roster's word for how the helper is.
    let can_read = ((log.can_steer_subagents || log.reads_helpers) && !rich::has_words(&log.items, all_steps))
        .then(|| roster.is_some_and(|roster| roster.status.is_over()));
    let own_card = tool.parent.is_some() || tool.id.contains(':');
    // A call that has not ended in the window's reading of it is at work, whether it waits for an answer or its state cannot be read.
    let running = matches!(phase, Phase::Working | Phase::Waiting | Phase::Unreadable);
    let transcript = can_read.is_some_and(|told_over| (told_over || !running) && (log.reads_helpers || own_card));
    let seen = this.is_open(&format!("subagent-seen-{}", tool.id), false);
    // A helper that has said nothing for as long as `QUIET_AFTER` says that instead of what it did last: the call that began it may stay open for ever, and nothing else would tell.
    let quiet = this.helper_quiet(ix, phase);
    let status = match quiet {
        Some(quiet) => Status { words: quiet_words(quiet), ink: Ink::Warn, moving: false },
        None => status_of(phase, says.as_deref(), doing.as_deref(), why.as_deref()),
    };
    let status_is_the_call = quiet.is_none() && says_nothing(phase, says.as_deref());
    Some(Read {
        phase,
        mark: Mark::of(phase, unread(phase, ix < log.history, seen)),
        status,
        quiet: quiet.is_some(),
        status_is_the_call,
        model,
        title,
        facts: roster.and_then(|row| row.glance.as_ref()?.facts_words(phase.is_over() || row.status.is_over())),
        stop: log.can_steer_subagents && running && own_card,
        transcript,
        sub,
        nested,
        strip,
        family: this.tree.family(&log.items, ix),
        lines: lines_of(&tool.details).to_vec(),
    })
}

// ---- the card --------------------------------------------------------------------------------------------------------------

fn mark_el(mark: Mark, ix: usize, theme: Theme) -> AnyElement {
    // One size for every state (`DOT`): at work the dot is in the ink of the words, and the status line under the title moves.
    let inner = match mark {
        Mark::Running => widgets::dot(theme.text, DOT).into_any_element(),
        Mark::Waiting => widgets::dot(theme.waiting, DOT).into_any_element(),
        Mark::Done | Mark::Stopped | Mark::Unknown => widgets::dot(theme.text_faint, DOT).into_any_element(),
        Mark::Unread => widgets::dot(theme.done, DOT).into_any_element(),
        Mark::Failed => widgets::dot(theme.failed_mark(), DOT).into_any_element(),
    };
    let slug = mark.slug();
    named(div().flex_none().w(px(SLOT)).h(px(rich::TOOL_LINE)).flex().items_center().justify_center().child(inner), move || format!("chat-subagent-mark-{ix}-{slug}")).into_any_element()
}

/// The card of the subagent that the call `tool` at `ix` began: `root` is the row of the list that is measured again when it opens, and `depth` how deep it is among the
/// calls of subagents (`chat_tools::DEPTH`).
pub(super) fn card(tool: &Tool, (ix, root, depth): (usize, usize, usize), state: ToolState, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    face(tool, (ix, root, depth), false, state, theme, mono, view, cx)
}

/// The card, drawn as one of the rows under another card (`nested`) or as a card of the Thread.
#[allow(clippy::too_many_arguments)]
fn face(tool: &Tool, (ix, root, depth): (usize, usize, usize), nested: bool, state: ToolState, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let Some(read) = view.read_with(cx, |this, cx| read_card(this, tool, ix, state, cx)).ok().flatten() else {
        return div().into_any_element();
    };
    let dim = dim(theme);
    let line = rich::TOOL_LINE;
    let key = format!("tool-{ix}");
    let has_body = read.opens();
    let (open, moving) = if has_body { view.read_with(cx, |this, _| this.disclosure(&key, false, widgets::Tempo::OPEN)).unwrap_or((false, None)) } else { (false, None) };

    // The title, and after it the model label: the title is the name, in the ink of text (a nested row is quieter, as Cursor's is).
    let title_ink = if nested { rich::thing_ink(theme) } else { theme.text };
    let name_slug = crate::probe::slug(&read.title, || ix.to_string());
    let title = named(
        div().min_w_0().truncate().text_size(px(THREAD_ROW)).text_color(title_ink).child(SharedString::from(read.title.clone())),
        move || format!("chat-subagent-object-{ix}-{name_slug}"),
    );
    let label = read.model.clone().map(|mut model| {
        model.label = crate::graphemes::middle(&model.label, 24);
        let probe = if model.hover.is_some() { format!("chat-subagent-model-{ix}") } else { format!("chat-subagent-kind-{ix}") };
        let label = div().id(("subagent-model", ix)).max_w_full().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim).child(SharedString::from(model.label.clone()));
        // The hover is what Cursor's has, the kind and the model, and no `Edit`: no agent of ours lets the model of a running subagent be changed.
        let label = match model.hover {
            Some(hover) => {
                let tip: Tip = match hover.kind {
                    Some(kind) => Box::new(widgets::tip_with(hover.model, kind, theme)),
                    None => Box::new(widgets::tip_of(hover.model, None, theme)),
                };
                label.tooltip(move |window, cx| tip(window, cx))
            }
            None => label,
        };
        named(label, move || probe).into_any_element()
    });
    let title_row = div().w_full().min_w_0().h(px(line)).line_height(px(line)).flex().items_center().gap(px(S2)).child(title).children(label);

    // The status line: held for `Dur::HOLD` and rolled to the next words, and shimmering while the subagent works.
    let status_ink = match read.status.ink {
        Ink::Quiet => dim,
        Ink::Warn => theme.warn,
    };
    let says_slug = crate::probe::slug(&read.status.words, || "says".to_string());
    let rolling = motion::Rolling::new(("subagent-says", ix), read.status.words.clone(), THREAD_ROW, status_ink).probe(format!("chat-subagent-says-{ix}-{says_slug}"));
    let rolling = if read.status.moving { rolling.shimmered(("subagent-shimmer", ix)) } else { rolling };
    // An open card shows the call that is at work as the last row of its strip: the line under the title does not say it again.
    let repeats = ((open || moving.is_some()) && read.status_is_the_call) || read.title.trim().eq_ignore_ascii_case(read.status.words.trim());
    let status = (!read.status.words.is_empty() && !repeats).then(|| div().w_full().min_w_0().h(px(line)).line_height(px(line)).child(rolling));

    // The actions of the card show when the pointer is on it or the keyboard is among them, as the ways of a row of the Thread's one card do.
    let group: SharedString = format!("subagent-{ix}-card").into();
    let mut ways: Vec<AnyElement> = Vec::new();
    if read.stop {
        let (id, agent, door, probe) = (read.sub.clone(), tool.agent.clone().unwrap_or_else(|| "subagent".to_string()), view.clone(), read.sub.clone());
        ways.push(
            named(
                thread_card::action(("chat-subagent-tree-stop", ix), format!("subagent-stop-{ix}"), tr!("Stop"), dim).on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    door.update(cx, |this, cx| this.cancel_subagent(id.clone(), agent.clone(), cx)).ok();
                }),
                move || format!("chat-subagent-tree-stop-{probe}"),
            )
            .into_any_element(),
        );
    }
    if read.transcript {
        let (card_id, door, probe) = (tool.id.clone(), view.clone(), read.sub.clone());
        ways.push(
            named(
                // The words are read out of the agent's file by the side view as it opens (`subagent_view`), and shown there: the chip opens that view.
                thread_card::action(("chat-subagent-tree-transcript", ix), format!("subagent-transcript-{ix}"), tr!("Transcript"), dim).on_click(move |_: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    door.update(cx, |this, cx| this.open_subagent_view(card_id.clone(), window, cx)).ok();
                }),
                move || format!("chat-subagent-transcript-{probe}"),
            )
            .into_any_element(),
        );
    }
    let kept_by = view.read_with(cx, |this, cx| this.stop_handle(&format!("subagent-ways-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
    // A helper that has gone quiet shows its Stop beside the notice, so that nobody has to guess that the pointer finds it.
    let shown = if read.quiet { 1.0 } else { 0.0 };
    let ways_part = (!ways.is_empty()).then(|| {
        div()
            .id(("subagent-ways", ix))
            .track_focus(&kept_by)
            .flex_none()
            .flex()
            .items_center()
            .h(px(line))
            .gap(px(2.0))
            .opacity(shown)
            .group_hover(group.clone(), |style| style.opacity(1.0))
            .in_focus(|style| style.opacity(1.0))
            .children(ways)
    });

    let toggle = view.clone();
    let stop = view.read_with(cx, |this, cx| this.stop_handle(&format!("tool-open-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
    let (press_key, seen_key) = (key.clone(), format!("subagent-seen-{}", tool.id));
    let assign = assign_card::of(tool, view, theme, cx);
    let name = SharedString::from(header_name(&read.title, read.model.as_ref().map(|model| model.label.as_str()), &read.status.words));
    let header = div()
        .id(("subagent", ix))
        .group(group)
        .relative()
        .w_full()
        .flex()
        .items_start()
        .gap(px(S2))
        .px(px(user_box::OUTDENT))
        .py(px(1.0))
        .shaped(Form::Chip)
        .when(has_body, |this| {
            let line = this.cursor_pointer().lit_shaped(&theme, Lit::Row).on_click(move |_: &ClickEvent, _, cx| {
                let (key, seen) = (press_key.clone(), seen_key.clone());
                toggle
                    .update(cx, |this, cx| {
                        // Opening it is reading it: a card that ended is no longer unread.
                        this.flipped.insert(seen);
                        this.toggle(&key, root, cx);
                    })
                    .ok();
            });
            // The card that opens is a stop of the Tab key like the buttons of the bar: Enter and Space open it. A reader finds it as a button that says what the card is and whether it is open,
            // as the line of a run does; a card with nothing to open is no button.
            crate::controls::key_stop(line, &stop, format!("tool-open-{ix}"), &theme).role(gpui_kit::Role::Button).aria_label(name).aria_expanded(open)
        })
        .child(mark_el(read.mark, ix, theme))
        .child(div().flex_1().min_w_0().flex().flex_col().child(title_row).children(status))
        .children(ways_part);
    // What the subagent was sent to do is a card of its own when the pointer has rested on the header (`assign_card`).
    let header = match assign {
        Some(card) => header.tooltip_show_delay(assign_card::REST).tooltip(move |window, cx| card(window, cx)),
        None => header,
    };

    // The subagents that this one started stand under the header, one card for each, in the room that the title has.
    let rows: Vec<AnyElement> = read
        .nested
        .iter()
        .filter_map(|at| {
            let (child, child_state) = call_at(view, *at, cx)?;
            Some(match depth < tools::DEPTH {
                true => face(&child, (*at, root, depth + 1), true, child_state, theme, mono, view, cx),
                false => super::tool_row(&child, *at, root, theme, mono, view, cx),
            })
        })
        .collect();

    let header = named(header, move || format!("chat-tool-{ix}"));
    // A window test reads the node that a reader is given (inert outside a test).
    #[cfg(test)]
    let header = gpui_kit::TestSupportExt::test_support(header);
    let mut body_card = div().relative().flex().flex_col().when(!nested, |this| this.ml(px(-user_box::OUTDENT))).child(header);
    if !rows.is_empty() {
        body_card = body_card.child(div().w_full().flex().flex_col().pl(px(SLOT + user_box::OUTDENT)).children(rows));
    }
    if open || moving.is_some() {
        let facts = read.facts.as_deref().map(|facts| {
            let slug = crate::probe::slug(facts, || ix.to_string());
            let model = read.model.as_ref().and_then(|line| line.hover.as_ref()).map(|hover| hover.model.as_str());
            let extra = identity::extra_facts(facts, model, &read.status.words);
            let detail = div().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim).child(SharedString::from(extra));
            named(detail, move || format!("chat-subagent-facts-{ix}-{slug}")).into_any_element()
        });
        let steps = strip_body(&read.strip, read.status_is_the_call, (ix, root, depth), &tool.id, theme, mono, view, cx);
        let content = named(div().w_full().px(px(user_box::OUTDENT)).py(px(S1)).flex().flex_col().gap(px(S1)).children(facts).children(steps), move || format!("chat-tool-body-{ix}"));
        // What opens grows from its header and comes clear as it grows, and goes back the same way.
        body_card = body_card.child(motion::reveal(content, ("tool-body", ix), moving, widgets::Tempo::OPEN));
    } else {
        forget_named(&format!("chat-tool-body-{ix}"));
    }
    body_card.into_any_element()
}

/// The body of the card of a helper in the Thread, as one strip: the count of the calls before the last ones over them, the calls as rows and what the helper said where it came, its answer, and under
/// the answer, where only its last lines are shown, the note that says so. The count and the note are presses that open the helper's side view, where the rest is (`open_subagent_view`).
#[allow(clippy::too_many_arguments)]
fn strip_body(strip: &Strip, says_work: bool, (ix, root, depth): (usize, usize, usize), card_id: &str, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let dim = dim(theme);
    let (rows, _) = rich::step_rows(&strip.steps, depth, root, theme, mono, view, cx);
    // Where the line under the title does not say that the helper is at work (`Read::status_is_the_call`), the strip says it while it has nothing else to show.
    let waiting = rows.is_empty() && strip.earlier == 0 && says_work;
    // The rows stand where the words of the strip stand (the count, the answer, the note): at the title's text, and not a little before it.
    let rows = (!rows.is_empty()).then(|| div().w_full().flex().flex_col().gap(px(S1)).pl(px(S2)).children(rows).into_any_element());
    // A line that says that there is more, and that a press on it goes to the rest.
    let to_pane = |slot: &'static str, words: String| -> AnyElement {
        let (door, key) = (view.clone(), card_id.to_string());
        let name = format!("chat-subagent-{slot}-{ix}");
        named(
            div()
                .id((slot, ix))
                .px(px(S2))
                .text_size(px(THREAD_META))
                .text_color(dim)
                .cursor_pointer()
                .hover(move |style| style.text_color(theme.text))
                .child(SharedString::from(words))
                .on_click(move |_: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    door.update(cx, |this, cx| this.open_subagent_view(key.clone(), window, cx)).ok();
                }),
            move || name,
        )
        .into_any_element()
    };
    let earlier = (strip.earlier > 0).then(|| to_pane("subagent-earlier", earlier_words(strip.earlier)));
    let note = strip.answer_cut.map(|lines| to_pane("subagent-cut", cut_words(lines)));
    // What the helper answered is words, as what it said on the way is (`rich::helper_words`): a line of it wraps where the card ends, and is not cut short in a box of code.
    let paragraphs: Vec<String> = tools::paragraphs(&rich::plain(&strip.answer)).into_iter().filter(|text| !text.trim().is_empty()).collect();
    let answer = (!paragraphs.is_empty()).then(|| {
        named(
            div()
                .w_full()
                .px(px(S2))
                .flex()
                .flex_col()
                .gap(px(S1))
                .text_size(px(THREAD_ROW))
                .line_height(px(rich::TOOL_LINE))
                .children(paragraphs.into_iter().map(|text| div().w_full().child(SharedString::from(text)))),
            move || format!("chat-subagent-answer-{ix}"),
        )
        .into_any_element()
    });
    Some(
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(S1))
            .ml(px(S3))
            .pl(px(S2))
            .when(waiting, |this| this.child(div().px(px(S2)).text_size(px(THREAD_META)).text_color(dim).child(tr!("Working\u{2026}"))))
            .children(earlier)
            .children(rows)
            .children(answer)
            .children(note)
            .into_any_element(),
    )
}

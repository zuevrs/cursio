//! The one row over the field (build125, `foot_stack_calm`; the owner's words of 2026-11-02: the place by the message field "fills up fast with offers,
//! agents, plans and the rest"). What stood over the card as strips and pills, one above the other (the roster of the agents, the panes the Thread
//! started, the offered files, the pills of the changes and the server, the plan, the queued lines), is ONE row of pills here: each pill says
//! in two words what it holds (`Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`) and is there only while it has something to say, and a press on a pill
//! opens its tray over it, which holds what the strip held. The row is one row at every width: what does not fit is folded into one pill, `+2`, whose tray
//! lists the rest.
//!
//! This file is the rule and nothing else: what the Thread knows (`Facts`) in, the pills of the row and what is folded (`Row`) out, as a function of the
//! facts and of the room, with no clock and nothing random, so that the same facts are the same row. The drawing of the pills and of their trays is
//! `foot_chips.rs`.

/// What can stand in the row, in the ONE order that the row has them: what the agent is doing (its plan, its helpers, what it left running, what waits for it), what is offered
/// to the message, and then the state of the folder (its changes, the server that the session started). What it left running stands by the helpers' chip, as Cursor's `Terminals`
/// pill stands by its `Agents` pill, and so it is folded behind `+N` after the chips that come later and not before them. The branch is no kind of
/// it now: where the Thread works, `folder > branch`, is the chain at the left of the bar's foot (`branch_chip`). A kind
/// that has nothing to say has no chip, and the order of the others does not move. The load of the Mac has none either (his A1085f: `Mac is busy` stood last in every Thread and
/// told nobody what to do). What the Thread has off (`Undo off`) has no kind (fix227, the owner's A612): it is
/// a state that calls for nothing, and a Thread with no way back has no `Undo All`; the engine still tells the word (`chat::QuietKey::Undo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Kind {
    Plan,
    Agents,
    Running,
    /// The card of a side that is out of sight (b2677, `slot.rs`): its answer is on its way, it has come, or the side failed, and a press on the chip brings the card back.
    Side,
    Queue,
    Files,
    Changes,
    Ports,
}

impl Kind {
    /// All of them, in the order of the row.
    #[cfg(test)]
    pub(super) const ALL: [Kind; 8] = [Kind::Plan, Kind::Agents, Kind::Running, Kind::Side, Kind::Queue, Kind::Files, Kind::Changes, Kind::Ports];

    /// The name of its chip, which a script presses (`ctl chat-foot-chip-plan`).
    pub(super) fn probe(self) -> &'static str {
        match self {
            Kind::Plan => "chat-foot-chip-plan",
            Kind::Agents => "chat-foot-chip-agents",
            Kind::Side => "chat-foot-chip-side",
            Kind::Queue => "chat-foot-chip-queue",
            Kind::Files => "chat-foot-chip-files",
            Kind::Changes => "chat-foot-chip-changes",
            Kind::Ports => "chat-foot-chip-ports",
            Kind::Running => "chat-foot-chip-running",
        }
    }
}

/// The colour of a dot on a chip. Every chip but the one of the agents and the one of a side has a dot only where the thing needs the person (`Waiting`: a pane that was started asks;
/// `Danger`: one that failed). The chip of the agents is a tab that stands for a card of helpers, and so it always says how they stand with ONE dot: those two, and
/// `Working` while one is at work and `Done` once every one is over (`agents_dot`). The chip of a side that is out of sight says how its answer stands the same way:
/// `Working` while it is on its way, `Done` when it has come, `Danger` when the side failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dot {
    Waiting,
    Danger,
    Working,
    Done,
}

/// How far a plan has come, where it has steps to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlanFacts {
    pub done: usize,
    pub of: usize,
}

impl PlanFacts {
    /// The plan of a turn that goes on, or none where it is done (or has no steps): a plan that is all done has no chip, the card of it in the Thread
    /// says how it came out.
    pub(super) fn at(done: usize, of: usize) -> Option<PlanFacts> {
        (of > 0 && done < of).then_some(PlanFacts { done, of })
    }
}

/// What the Thread knows of the agents that it started or that its agent started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct AgentsFacts {
    /// How many helpers the card of the agents lists, the ones that are over too: the roster of the subagents that a turn that goes on keeps (`subagent_list::stands`,
    /// to say how they came out) and the panes that this Thread started and that are still open though they are done (their Open and Stop, their answers and what
    /// the family cost are in that card). It is the number of the chip (`Agents 3`): a tab is counted by what is behind it, not by what is at work now.
    pub started: usize,
    /// How many of them are at work now: the subagents that run, and the panes that the Thread started that work, wait for the person or are on their way up.
    pub running: usize,
    /// How many of those are the Thread's own helpers and programs, the ones that its list shows (`subagent_list`): where there are any the chip says `N working`, and where only panes work it
    /// says what it always did (`Agents 3`), since a pane is an agent of its own in a pane of its own.
    pub helpers_working: usize,
    pub unread_results: usize,
    /// Whether one of the panes that the Thread started asks the person something.
    pub asks: bool,
    /// Whether one of the panes that the Thread started failed.
    pub failed: bool,
    /// Whether the last start of an agent was refused by the caps (`family::Bar::refused`): the note of it is the head of the card of the agents, and it
    /// is the chip alone (`Agents`, with the dot of what went wrong) where none was started, so that a refusal is not lost with the bar that said it.
    pub refused: bool,
    /// Whether the agent of the Thread keeps a workflow run that is not over (`cursio workflow`): the card behind the chip has its row, so the chip stays where no helper was started.
    pub run: bool,
    /// Whether that run is cut by a restart and waits to be taken up again (`Continue` on its row): the dot of the chip waits with it, as it does for a helper that asks.
    pub run_waits: bool,
    /// How many handoffs of the Thread's assistant were put away with `Later` and wait for a yes: the card behind the chip has a row for each, with the way back to its card, so the chip stays
    /// where no helper was started, and its dot waits with them.
    pub offers: usize,
    /// How many standing rules of the Thread's assistant hold: the card behind the chip lists them, each with the way to take it back.
    pub rules: usize,
    /// Whether the card behind the chip is open now: the chip stays under it while it is, so that the card does not shut under the person's eyes when the last helper ends.
    pub open: bool,
    /// How many of the panes that are over and well have no row in the Thread that says how they ended (`Item::Report`: `opencode is done: ...`, with the result a press away): the chip is then
    /// the way to what they said, and stays.
    pub unreported: usize,
}

impl AgentsFacts {
    /// Whether every helper that was started is over and came out well, and nothing is left that the chip is the way to: none at work, none that asks or failed, no refused start, no run, no handoff
    /// that waits for a yes, no rule that holds, and the Thread says how each of them ended (`unreported`). A chip that counted them would say that a second time; it comes back with the first
    /// thing that is not so, and it stays while its card is open.
    fn is_settled(&self) -> bool {
        self.started > 0
            && self.running == 0
            && self.unreported == 0
            && self.unread_results == 0
            && !(self.asks || self.failed || self.refused || self.run || self.run_waits)
            && self.offers == 0
            && self.rules == 0
            && !self.open
    }
}

/// The ONE dot of the chip of the agents: the state of the helper that most wants a look. What asks comes first (it is what the card opens by itself for, and
/// `mark::Status` puts it first too), then what failed (a refused start is that too), then a run that waits to be taken up again, then what is at work (a run that
/// works too), then, where every one is over, `Done`. None where there is nothing to say at all.
pub(super) fn agents_dot(agents: &AgentsFacts) -> Option<Dot> {
    if agents.asks {
        Some(Dot::Waiting)
    } else if agents.failed || agents.refused {
        Some(Dot::Danger)
    } else if agents.run_waits || agents.offers > 0 {
        Some(Dot::Waiting)
    } else if agents.running > 0 || agents.run {
        Some(Dot::Working)
    } else if agents.started > 0 {
        Some(Dot::Done)
    } else {
        None
    }
}

/// What the Thread knows that the row could say. The caller fills it from the conversation, the window's sources and the state of the field; the row
/// reads nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    /// The plan of the turn that goes on, while it has steps to take and the card of it is out of sight.
    pub plan: Option<PlanFacts>,
    /// Whether the agent has a goal: where there is no plan the chip is the goal's.
    pub goal: bool,
    pub agents: AgentsFacts,
    /// How the answer of a side stands while its card is out of sight: the dot of the chip that brings the card back. None while the card is in sight, and where
    /// there is no side.
    pub side: Option<Dot>,
    /// How many messages wait for their turn (the ones that wait for the agent to come up too).
    pub queued: usize,
    /// How many files are offered to the message and not turned away.
    pub files: usize,
    /// Whether the command that failed last is offered too (`Add the error of ...`), and not turned away. It stands under the files in the card of the
    /// same chip, and is the chip alone (`Error`) where no file is offered.
    pub error: bool,
    /// What the chip of the changes says (the commit that is offered, or the next step of git), where one is offered.
    pub changes: Option<String>,
    /// What the server's chip says (`127.0.0.1:3000`), where the session started one.
    pub ports: Option<String>,
    /// How many programs the agent left running (`chat::ChatLog::running`, b869): the chip `Running 2` stands after the helpers' chip, and
    /// it is there only while there are some, as the plan's is only while it has steps. It is no call on the person, so it has no dot.
    pub running: usize,
    /// Whether the Thread asks the person something in a card of its own (a question, a permission, a plan to approve): that card is the one thing over
    /// the field then, and the row is not drawn. It is what the person has to answer, and nothing stands over it.
    pub asking: bool,
}

/// One chip of the row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chip {
    pub kind: Kind,
    pub text: String,
    pub dot: Option<Dot>,
    /// Whether a glyph stands before the words (the server's chip has the globe), which takes room as a dot does.
    pub lead: bool,
}

/// How wide a whole pill is drawn, in points, given its words and whether a dot or a glyph stands before them. The row in a window asks the font (`foot_chips::pill_width`); `width_of` is the
/// planner's own guess, which the tests use.
pub(super) type Measure<'a> = &'a dyn Fn(&str, bool) -> f32;

impl Chip {
    /// How wide the chip is drawn, in points, as the planner takes it where nothing has measured its words (`width_of`): its words at the size of a chip's words and its room at the sides, and the dot.
    #[cfg(test)]
    pub(super) fn width(&self) -> f32 {
        self.width_by(&width_of)
    }

    /// How wide the chip is drawn when `measure` tells.
    pub(super) fn width_by(&self, measure: Measure) -> f32 {
        measure(&self.text, self.dot.is_some() || self.lead)
    }
}

/// The size of the words of a pill: 13, the size of Cursor's `Pill` label (ui_kit/m03061 sizes `md` and `lg` take the base type of its scale, 13 with a line of 16, and the follow-up pills set
/// only the line and tabular digits on it, composer/m09032). The labels of the bar stay at 12; a pill is not one of them.
pub(super) const LABEL: f32 = 13.0;
/// What the room round the words of a pill is (10 points at each side: Cursor's `Agents` pill is `0 10`, `ui-agent-tray__prompt-header-agents-pill`, composer/m09032), how wide a
/// letter is at the size of a pill's words (six tenths of it: a little over what the face has, so that a pill that the planner kept is never cut by the room it was kept
/// in; measured on the pills of the row, the words `Queue 2` are 45 wide at 11 and 48 at 12, and 7 letters of 7.2 are 50), and what a dot of 7 points or a glyph takes with the 8 points
/// after it.
pub(super) const SIDE: f32 = 10.0;
#[cfg(test)]
const LETTER: f32 = 0.6 * LABEL;
pub(super) const LEAD: f32 = 15.0;
/// What is between two chips: 4, as in Cursor's row of pills over its follow-up field (`ScrollingPillRow`, `row: gap: var(--cursor-spacing-1)`, ui_kit/m03933, the row of the follow-up header,
/// commands_keys/m08831). It was 8, which read as a row of separate buttons and not as one row of pills.
pub(super) const GAP: f32 = 4.0;
/// What the working line keeps of the row when it stands in it: it shrinks to this and no further before a chip is folded.
pub(super) const PILL_LEAST: f32 = 116.0;

/// The planner's guess of a pill's width where nobody has measured its words: a count of letters at `LETTER` each, the room at the sides and the dot. It is over what the face has on purpose, so
/// that a pill that the planner kept is never cut by the room it was kept in; the row in a window does not use it (`plan_by` is given the font's own widths: a guess that is a letter too wide
/// in every pill folded `Files 3` into `+1` at 410 points where the four pills take 290 of the 320), and the tests that need a width of their own do.
#[cfg(test)]
fn width_of(text: &str, lead: bool) -> f32 {
    2.0 * SIDE + text.chars().count() as f32 * LETTER + if lead { LEAD } else { 0.0 }
}

/// How big the dot is that begins a chip, in points.
pub(super) const DOT: f32 = 7.0;

/// The chip that holds what did not fit: `+N`, with the waiting dot where what it holds has a pane that asks the person something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct More {
    pub count: usize,
    pub dot: Option<Dot>,
}

impl More {
    pub(super) fn text(&self) -> String {
        format!("+{}", self.count)
    }

    #[cfg(test)]
    pub(super) fn width(&self) -> f32 {
        self.width_by(&width_of)
    }

    pub(super) fn width_by(&self, measure: Measure) -> f32 {
        measure(&self.text(), self.dot.is_some())
    }
}

/// The row: the chips that stand in it, and, where some did not fit, the chip that holds them (`+2`) and what it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Row {
    /// In the row, in the order of the row.
    pub chips: Vec<Chip>,
    /// What did not fit, in the order of the row: the card of `more` lists it.
    pub folded: Vec<Chip>,
    /// The chip that holds what was folded.
    pub more: Option<More>,
}

impl Row {
    /// Whether the row has nothing to draw: no chip. (The row has no height of its own: it is in the strip that stands on the field's top edge, in one line with the working line.)
    pub(super) fn is_empty(&self) -> bool {
        self.chips.is_empty() && self.more.is_none()
    }

    /// How wide the chips are drawn together, with what is between them.
    #[cfg(test)]
    pub(super) fn width(&self) -> f32 {
        let mut widths: Vec<f32> = self.chips.iter().map(Chip::width).collect();
        widths.extend(self.more.iter().map(More::width));
        widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32
    }

    /// Whether the chip of this kind is in the row or behind `+N`.
    pub(super) fn has(&self, kind: Kind) -> bool {
        self.chips.iter().chain(self.folded.iter()).any(|chip| chip.kind == kind)
    }
}

/// The chips that the facts have, in the order of the row: a kind that has nothing to say is not one of them. Nothing at all where the Thread asks.
pub(super) fn chips(facts: &Facts) -> Vec<Chip> {
    if facts.asking {
        return Vec::new();
    }
    let mut chips = Vec::new();
    let mut put = |kind: Kind, text: String, dot: Option<Dot>, lead: bool| chips.push(Chip { kind, text, dot, lead });
    if let Some(plan) = facts.plan {
        put(Kind::Plan, tr_f!("Plan {}/{}", plan.done, plan.of), None, false);
    } else if facts.goal {
        put(Kind::Plan, tr!("Goal").to_string(), None, false);
    }
    if (facts.agents.started > 0 || facts.agents.refused || facts.agents.run || facts.agents.offers > 0 || facts.agents.rules > 0) && !facts.agents.is_settled() {
        // The count is every helper that was started, the ones that are over too, and the dot is the state of the one that most wants a look (`agents_dot`). With none started the
        // chip is the refusal's (`Agents`) or the run's (`Workflow`): the card behind it is the same.
        // What is at work in the Thread's own list says so (`2 working`: Cursor's pill, a count of what works and nothing else); the pill that holds only what ended, or only panes, says how many there are (`Agents 3`).
        let text = if facts.agents.asks {
            tr!("Needs you").to_string()
        } else if facts.agents.failed {
            tr!("Failed").to_string()
        } else if facts.agents.helpers_working > 0 {
            tr_f!("{n} working", n = facts.agents.running)
        } else if facts.agents.unread_results > 0 {
            tr_f!("Results {n}", n = facts.agents.unread_results)
        } else if facts.agents.started > 0 {
            tr_f!("Agents {}", facts.agents.started)
        } else if facts.agents.run && !facts.agents.refused && facts.agents.offers == 0 && facts.agents.rules == 0 {
            tr!("Workflow").to_string()
        } else {
            tr!("Agents").to_string()
        };
        put(Kind::Agents, text, agents_dot(&facts.agents), false);
    }
    if facts.running > 0 {
        put(Kind::Running, tr_f!("Running {}", facts.running), None, false);
    }
    if let Some(dot) = facts.side {
        put(Kind::Side, tr!("Side answer").to_string(), Some(dot), false);
    }
    if facts.queued > 0 {
        put(Kind::Queue, tr_f!("Queue {}", facts.queued), None, false);
    }
    if facts.files > 0 {
        put(Kind::Files, tr_f!("Files {}", facts.files), None, false);
    } else if facts.error {
        put(Kind::Files, tr!("Error").to_string(), None, false);
    }
    if let Some(text) = &facts.changes {
        put(Kind::Changes, text.clone(), None, false);
    }
    if let Some(text) = &facts.ports {
        put(Kind::Ports, text.clone(), None, true);
    }
    chips
}

/// The row for these facts in `room` points with the planner's own guess of every width (`width_of`): what the tests use.
#[cfg(test)]
pub(super) fn plan(facts: &Facts, room: f32, pill: Option<f32>) -> Row {
    plan_by(facts, room, pill, &width_of)
}

/// The row for these facts in `room` points, where the working line has `pill` points of the line for itself (it is the first thing of the line, where it is
/// drawn at all: none where it is not), and `measure` tells how wide each pill is drawn: the row of a window gives the font's own widths, so a pill is folded only when it truly does not fit and not on a guess.
/// What does not fit is folded from the end of the order, one chip after another, into `+N`, until what is left and `+N` fit: it is never a second row. A room that holds nothing still has `+N` for what
/// there is, as the row is never taller than it is.
pub(super) fn plan_by(facts: &Facts, room: f32, pill: Option<f32>, measure: Measure) -> Row {
    let all = chips(facts);
    if all.is_empty() {
        return Row::default();
    }
    let room = room - pill.map_or(0.0, |pill| pill + GAP);
    let width_of_all = |chips: &[Chip]| chips.iter().map(|chip| chip.width_by(measure)).sum::<f32>() + GAP * chips.len().saturating_sub(1) as f32;
    if width_of_all(&all) <= room {
        return Row { chips: all, folded: Vec::new(), more: None };
    }
    let mut kept = all.len();
    loop {
        kept -= 1;
        let more = more_of(&all[kept..]);
        let fits = width_of_all(&all[..kept]) + if kept > 0 { GAP } else { 0.0 } + more.width_by(measure) <= room;
        if fits || kept == 0 {
            return Row { chips: all[..kept].to_vec(), folded: all[kept..].to_vec(), more: Some(more) };
        }
    }
}

/// The chip that holds what was folded: how many, and a dot where a pane that the Thread started asks the person something (the one thing that a chip
/// calls for).
fn more_of(folded: &[Chip]) -> More {
    // What calls for the person is not lost behind the count: a pane that asks, and the answer of a side that has come or the side that failed.
    let asks = folded.iter().any(|chip| match chip.kind {
        Kind::Agents => chip.dot == Some(Dot::Waiting),
        Kind::Side => matches!(chip.dot, Some(Dot::Done | Dot::Danger)),
        _ => false,
    });
    More { count: folded.len(), dot: asks.then_some(Dot::Waiting) }
}

/// What is open over the row: a chip's card, or the card of `+N`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Chip(Kind),
    More,
}

/// Which card is open over the row. One at a time: a press on another chip changes it, a press on the open one shuts it, and a card whose chip is gone is shut
/// with it. It also remembers which asks of the panes that the Thread started it has had its say about (`ask`), so that the card that a person shut for an ask
/// is not opened again for that same ask.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Hold {
    open: Option<Slot>,
    /// The asks that are up and that the row has seen, each the pane and the words of its question. An ask that is in here opened the card when it came, and
    /// what the person did with the card since is his.
    asked: Vec<(u32, String)>,
}

impl Hold {
    pub(super) fn open(&self) -> Option<Slot> {
        self.open
    }

    /// Whether the card of this kind is the open one.
    pub(super) fn is_open(&self, kind: Kind) -> bool {
        self.open == Some(Slot::Chip(kind))
    }

    /// A press on a chip: its card opens, the open one goes; where it was the open one, it shuts.
    pub(super) fn toggle(&mut self, slot: Slot) {
        self.open = if self.open == Some(slot) { None } else { Some(slot) };
    }

    pub(super) fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    /// Looks at the row as it is now: the card of a chip that is gone (the queue went empty, the plan is done) is shut, and so is the card of `+N` where
    /// nothing is folded. Says whether a card was shut.
    pub(super) fn keep(&mut self, row: &Row) -> bool {
        let there = match self.open {
            None => return false,
            Some(Slot::Chip(kind)) => row.has(kind),
            Some(Slot::More) => row.more.is_some(),
        };
        if !there {
            self.open = None;
        }
        !there
    }

    /// Looks at the asks of the panes that the Thread started as they are in this frame (`now`: each the pane and the words of its question). What needs the
    /// person is never left behind a chip that he has to find, so an ask that the row has not seen opens the card of the agents in this very frame, in the
    /// place of the card that was open, which is not brought back. An ask is NEW when it is another pane, the same pane asking again after it was answered, or
    /// the same pane asking something else. An ask that is already known opens nothing, so a card that was shut by a press, by Escape or by a press away stays
    /// shut for it; an ask that has ended is forgotten, so that the pane asking again is new. Where something else stands over the field (`waits`: the Thread's
    /// own question, which wins, or the list of what can be named) the card would stand under it: a new ask waits, unseen, for the first frame in which it can
    /// open. Says whether a card was opened.
    pub(super) fn ask(&mut self, now: &[(u32, String)], row: &Row, waits: bool) -> bool {
        self.asked.retain(|ask| now.contains(ask));
        if waits || !row.has(Kind::Agents) {
            return false;
        }
        let fresh: Vec<(u32, String)> = now.iter().filter(|ask| !self.asked.contains(ask)).cloned().collect();
        if fresh.is_empty() {
            return false;
        }
        self.asked.extend(fresh);
        self.open = Some(Slot::Chip(Kind::Agents));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_facts() -> Facts {
        Facts {
            plan: PlanFacts::at(3, 7),
            goal: false,
            agents: AgentsFacts { started: 2, running: 2, ..AgentsFacts::default() },
            side: None,
            queued: 2,
            files: 3,
            error: false,
            changes: Some("Commit".into()),
            ports: Some("127.0.0.1:3000".into()),
            running: 0,
            asking: false,
        }
    }

    /// Facts that have exactly the kinds of the set `bits` (bit n is the kind n of `Kind::ALL`).
    fn facts_with(bits: u32) -> Facts {
        let has = |kind: Kind| bits & (1 << Kind::ALL.iter().position(|each| *each == kind).unwrap()) != 0;
        Facts {
            plan: has(Kind::Plan).then(|| PlanFacts::at(1, 4).unwrap()),
            agents: AgentsFacts { started: usize::from(has(Kind::Agents)), running: usize::from(has(Kind::Agents)), ..AgentsFacts::default() },
            side: has(Kind::Side).then_some(Dot::Done),
            queued: usize::from(has(Kind::Queue)),
            files: usize::from(has(Kind::Files)),
            changes: has(Kind::Changes).then(|| "Commit".to_string()),
            ports: has(Kind::Ports).then(|| "127.0.0.1:3000".to_string()),
            running: usize::from(has(Kind::Running)),
            ..Facts::default()
        }
    }

    fn kinds(chips: &[Chip]) -> Vec<Kind> {
        chips.iter().map(|chip| chip.kind).collect()
    }

    #[test]
    fn the_chips_say_what_they_hold_in_two_words() {
        let words: Vec<String> = chips(&all_facts()).into_iter().map(|chip| chip.text).collect();
        assert_eq!(words, ["Plan 3/7", "Agents 2", "Queue 2", "Files 3", "Commit", "127.0.0.1:3000"]);
    }

    #[test]
    fn every_combination_of_what_there_is_gives_the_chips_of_what_there_is_in_the_one_order() {
        for bits in 0..(1u32 << Kind::ALL.len()) {
            let facts = facts_with(bits);
            let got = kinds(&chips(&facts));
            let want: Vec<Kind> = Kind::ALL.iter().enumerate().filter(|(n, _)| bits & (1 << n) != 0).map(|(_, kind)| *kind).collect();
            assert_eq!(got, want, "the chips of {bits:08b}");
            assert!(got.windows(2).all(|pair| pair[0] < pair[1]), "in the order of the row: {got:?}");
        }
    }

    // fix227 (the owner's A612): `Undo off` has no kind, so no chip. The two tests of that chip went with it: the one that it was the last chip of the row, the first to be folded and
    // no call on the person, and the one that its card was shut with the word when the engine took the word away. The window test `foot_undo` pins that a Thread whose undo is off draws
    // no chip for it and has the row that it has without it; the counts of what is folded behind `+N` for the other chips are the ones that the tests below have always held.
    #[test]
    fn every_kind_has_a_probe_name_of_its_own_under_the_one_prefix_that_a_frame_forgets() {
        let names: Vec<&str> = Kind::ALL.iter().map(|kind| kind.probe()).collect();
        let mut once = names.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), Kind::ALL.len(), "{names:?}");
        assert!(names.iter().all(|name| name.starts_with("chat-foot-chip-")), "a chip that is not drawn is forgotten by its prefix: {names:?}");
        // Mended to the new fact (fix227): `Undo off` was a kind of the row, `chat-foot-chip-undo`, and is none now.
        assert!(!names.contains(&"chat-foot-chip-undo"), "`Undo off` has no chip of its own: {names:?}");
        // Mended to the new fact (his A1085f): `Mac is busy` was the last kind of the row, `chat-foot-chip-busy`, and is none now.
        assert!(!names.contains(&"chat-foot-chip-busy"), "the Mac's load has no chip of its own: {names:?}");
        assert_eq!(Kind::Running.probe(), "chat-foot-chip-running");
    }

    // Mended to the new fact: the chip of what runs was the very last of the row and the first to be folded, when the list stood in the flow and the chip was a spare way to it. The chip is
    // the way in now, so it stands by the helpers' chip and goes behind `+N` after the chips that follow it, and not before them.
    #[test]
    fn what_the_agent_left_running_stands_by_the_helpers_only_while_something_runs_and_is_folded_after_the_chips_that_follow_it() {
        let two = Facts { running: 2, ..Facts::default() };
        assert_eq!(chips(&two), vec![Chip { kind: Kind::Running, text: "Running 2".into(), dot: None, lead: false }], "alone it is a row of one chip, with no dot");
        assert!(chips(&Facts { running: 0, ..Facts::default() }).is_empty(), "nothing left running, no chip");
        let all = Facts { running: 3, ..all_facts() };
        let got = chips(&all);
        assert_eq!(got.len(), 7);
        assert_eq!(kinds(&got)[..3], [Kind::Plan, Kind::Agents, Kind::Running], "right after the helpers' chip");
        assert_eq!(got[2].text, "Running 3");
        // A room that holds the first six and `+1` and no more: the server's chip, which is the last, goes behind the count, and what runs stays in the row.
        let six = got[..6].iter().map(Chip::width).sum::<f32>() + GAP * 5.0;
        let room = six + GAP + More { count: 1, dot: None }.width() + 0.5;
        let row = plan(&all, room, None);
        assert_eq!(kinds(&row.folded), [Kind::Ports], "{row:?}");
        assert!(kinds(&row.chips).contains(&Kind::Running), "what runs is still in the row: {row:?}");
        // A room that holds the first three and `+4`: what runs is the last of the three, and what came after it went first.
        let three = got[..3].iter().map(Chip::width).sum::<f32>() + GAP * 2.0;
        let room = three + GAP + More { count: 4, dot: None }.width() + 0.5;
        let row = plan(&all, room, None);
        assert_eq!(kinds(&row.chips), [Kind::Plan, Kind::Agents, Kind::Running], "{row:?}");
        assert_eq!(row.more, Some(More { count: 4, dot: None }), "what runs is no call on the person: the count has no dot for it");
        assert!(chips(&Facts { asking: true, ..all }).is_empty(), "what the Thread asks in a card of its own is the one thing over the field");
    }

    #[test]
    fn the_card_of_what_runs_is_shut_with_the_last_program() {
        let mut hold = Hold::default();
        let with = plan(&Facts { running: 1, ..Facts::default() }, 700.0, None);
        hold.toggle(Slot::Chip(Kind::Running));
        assert!(hold.is_open(Kind::Running) && !hold.keep(&with), "its chip is there");
        assert!(hold.keep(&plan(&Facts::default(), 700.0, None)), "the program ended: the card goes with the chip");
        assert_eq!(hold.open(), None);
    }

    // The three tests of the chip `Mac is busy` (the very last chip with the waiting dot, the first to be folded behind `+1`, and its card shut with the word) are gone with it (his A1085f): the
    // Mac's load is no kind of the row and no fact of it. The window test `no_busy_chip` pins that a Thread draws nothing for it, whatever the Mac does.
    #[test]
    fn a_kind_that_has_nothing_to_say_has_no_chip() {
        assert!(chips(&Facts::default()).is_empty(), "nothing known, nothing drawn");
        // A plan that is all done, or that has no steps, is no plan; a roster with nothing at work, no queue and no offers say nothing.
        assert_eq!(PlanFacts::at(5, 5), None, "an all-done plan has no chip");
        assert_eq!(PlanFacts::at(0, 0), None, "a plan with no steps has none");
        let quiet = Facts { plan: PlanFacts::at(5, 5), agents: AgentsFacts { asks: true, ..AgentsFacts::default() }, ..Facts::default() };
        assert!(chips(&quiet).is_empty(), "nothing was started, so the roster has no chip, whatever it says of asking");
        assert!(plan(&Facts::default(), 700.0, None).is_empty(), "an empty row is no chip");
        assert_eq!(plan(&Facts::default(), 700.0, None), Row::default());
    }

    #[test]
    fn a_refused_start_is_the_chip_of_the_agents_alone_with_the_dot_of_what_went_wrong_and_a_pane_that_asks_comes_first() {
        let refused = chips(&Facts { agents: AgentsFacts { refused: true, ..AgentsFacts::default() }, ..Facts::default() });
        assert_eq!(refused, vec![Chip { kind: Kind::Agents, text: "Agents".into(), dot: Some(Dot::Danger), lead: false }], "none was started, and the refusal is not lost");
        let both = chips(&Facts { agents: AgentsFacts { started: 2, running: 2, refused: true, ..AgentsFacts::default() }, ..Facts::default() });
        assert_eq!((both[0].text.as_str(), both[0].dot), ("Agents 2", Some(Dot::Danger)), "what was started is counted, and the refusal is still the dot");
        let asking = chips(&Facts { agents: AgentsFacts { started: 2, running: 2, asks: true, refused: true, ..AgentsFacts::default() }, ..Facts::default() });
        assert_eq!(asking[0].dot, Some(Dot::Waiting), "a pane that asks the person is what the dot says first");
    }

    // b2677: a card that is out of sight leaves a chip that brings it back, and the chip says how its answer stands: the dot is the only sign that an answer came while the card was away.
    #[test]
    fn a_side_that_is_out_of_sight_is_a_chip_after_the_agents_with_the_dot_of_how_its_answer_stands() {
        let side = |dot: Dot| chips(&Facts { side: Some(dot), ..Facts::default() });
        for dot in [Dot::Working, Dot::Done, Dot::Danger] {
            assert_eq!(side(dot), vec![Chip { kind: Kind::Side, text: "Side answer".into(), dot: Some(dot), lead: false }], "alone it is a row of one chip, with the dot of how the answer stands");
        }
        assert!(chips(&Facts::default()).is_empty(), "a card in sight, or no side, has no chip");
        let with = chips(&Facts { side: Some(Dot::Done), ..all_facts() });
        assert_eq!(kinds(&with), [Kind::Plan, Kind::Agents, Kind::Side, Kind::Queue, Kind::Files, Kind::Changes, Kind::Ports], "after the agents it stands among the things that the agent does");
        assert!(chips(&Facts { side: Some(Dot::Done), asking: true, ..all_facts() }).is_empty(), "what the Thread asks in a card of its own is the one thing over the field");
        assert_eq!(Kind::Side.probe(), "chat-foot-chip-side");
    }

    #[test]
    fn behind_the_count_a_side_that_answered_or_failed_lights_its_dot_and_one_that_works_does_not() {
        let folded = |dot: Dot| plan(&Facts { side: Some(dot), ..Facts::default() }, 10.0, None);
        for (dot, lit) in [(Dot::Working, None), (Dot::Done, Some(Dot::Waiting)), (Dot::Danger, Some(Dot::Waiting))] {
            let row = folded(dot);
            assert!(row.chips.is_empty() && row.has(Kind::Side), "nothing fits, and the chip is behind the count: {row:?}");
            assert_eq!(row.more.as_ref().map(|more| more.dot), Some(lit), "{dot:?}: an answer that has come is not lost behind `+N`");
        }
    }

    // Mended to the new fact (the chip of helpers that are all over and well says again what the Thread says of each of them): the chip counts every helper that was started, the ones that are over
    // too, and has ONE dot at all times, `Done` once none is at work; but where nothing is at work, nothing asks, failed or waits for a yes, it is no chip, except while its card is open. It was the chip
    // `Agents 3` with the dot of `Done` for the roster of a turn that ended.
    #[test]
    fn a_roster_that_is_shown_with_nothing_at_work_is_the_chip_of_the_agents_with_the_count_of_all_and_the_dot_of_done_only_while_its_card_is_open() {
        let ended = |agents: AgentsFacts| chips(&Facts { agents: AgentsFacts { started: 3, ..agents }, ..Facts::default() });
        assert!(ended(AgentsFacts::default()).is_empty(), "helpers that are all over and well have said how they came out in the Thread: no chip");
        assert_eq!(
            ended(AgentsFacts { open: true, ..AgentsFacts::default() }),
            vec![Chip { kind: Kind::Agents, text: "Agents 3".into(), dot: Some(Dot::Done), lead: false }],
            "the card that is open keeps the chip it hangs from, with the count of all and the dot of done"
        );
        // The first thing that is not over and well brings the chip back: a helper at work, one that asks or failed, a handoff that waits for a yes, a rule that holds, a run.
        for (what, agents) in [
            ("a helper at work", AgentsFacts { running: 1, ..AgentsFacts::default() }),
            ("a helper that asks", AgentsFacts { asks: true, ..AgentsFacts::default() }),
            ("a helper that failed", AgentsFacts { failed: true, ..AgentsFacts::default() }),
            ("a helper whose end the Thread does not say", AgentsFacts { unreported: 1, ..AgentsFacts::default() }),
            ("a run", AgentsFacts { run: true, ..AgentsFacts::default() }),
            ("a handoff that waits", AgentsFacts { offers: 1, ..AgentsFacts::default() }),
            ("a rule that holds", AgentsFacts { rules: 1, ..AgentsFacts::default() }),
        ] {
            assert_eq!(kinds(&ended(agents)), [Kind::Agents], "{what} is the chip's to say");
        }
        let not_listed = chips(&Facts { agents: AgentsFacts::default(), ..Facts::default() });
        assert!(not_listed.is_empty(), "nothing was started: no chip");
    }

    #[test]
    fn the_dot_of_the_agents_is_the_state_of_the_helper_that_most_wants_a_look() {
        let at = |agents: AgentsFacts| agents_dot(&AgentsFacts { started: 4, ..agents });
        assert_eq!(at(AgentsFacts::default()), Some(Dot::Done), "all over");
        assert_eq!(at(AgentsFacts { running: 1, ..AgentsFacts::default() }), Some(Dot::Working), "one at work");
        assert_eq!(at(AgentsFacts { running: 1, failed: true, ..AgentsFacts::default() }), Some(Dot::Danger), "one failed, one at work");
        assert_eq!(at(AgentsFacts { running: 2, asks: true, failed: true, ..AgentsFacts::default() }), Some(Dot::Waiting), "one asks: it is what the card opens for");
        assert_eq!(at(AgentsFacts { refused: true, ..AgentsFacts::default() }), Some(Dot::Danger), "a start that the caps refused is a failure");
        assert_eq!(agents_dot(&AgentsFacts::default()), None, "nothing started, nothing said");
        // A chip with a dot of any of the four is as wide as one with the waiting dot was: the room of the dot is the same.
        let chip = |dot: Dot| Chip { kind: Kind::Agents, text: "Agents 4".into(), dot: Some(dot), lead: false }.width();
        assert_eq!(chip(Dot::Working), chip(Dot::Waiting));
        assert_eq!(chip(Dot::Done), chip(Dot::Danger));
    }

    #[test]
    fn a_workflow_run_keeps_the_chip_of_the_agents_where_no_helper_was_started_and_gives_its_dot() {
        let only = |agents: AgentsFacts| chips(&Facts { agents, ..Facts::default() });
        let works = only(AgentsFacts { run: true, ..AgentsFacts::default() });
        assert_eq!(works.iter().map(|chip| (chip.kind, chip.dot)).collect::<Vec<_>>(), [(Kind::Agents, Some(Dot::Working))], "a run that works is a chip with the dot of work");
        let cut = only(AgentsFacts { run: true, run_waits: true, ..AgentsFacts::default() });
        assert_eq!(cut[0].dot, Some(Dot::Waiting), "a run that waits to be taken up again is a dot that waits");
        let refusal = only(AgentsFacts { refused: true, ..AgentsFacts::default() });
        assert_ne!(works[0].text, refusal[0].text, "the chip of a run says it is not the chip of a refused start, though the card behind it is the same");
        assert!(only(AgentsFacts::default()).is_empty(), "with no run, no helper and no refusal there is no chip, as it was");
        // With helpers the count is theirs, as it was, and the run only changes what the dot says.
        // (Helpers that are all over have a chip only while their card is open, `is_settled`.)
        let helpers = only(AgentsFacts { started: 2, open: true, ..AgentsFacts::default() });
        let both = only(AgentsFacts { started: 2, run: true, ..AgentsFacts::default() });
        assert_eq!(both[0].text, helpers[0].text, "the number of the chip is the helpers'");
        assert_eq!((helpers[0].dot, both[0].dot), (Some(Dot::Done), Some(Dot::Working)), "helpers that are over and a run that works: the dot is of work");
        // What asks and what failed stay before a run that waits, and a run that waits before the work of the helpers.
        let at = |agents: AgentsFacts| agents_dot(&AgentsFacts { started: 4, run: true, run_waits: true, ..agents });
        assert_eq!(at(AgentsFacts { asks: true, ..AgentsFacts::default() }), Some(Dot::Waiting));
        assert_eq!(at(AgentsFacts { failed: true, ..AgentsFacts::default() }), Some(Dot::Danger), "a helper that failed is what to look at first");
        assert_eq!(at(AgentsFacts { running: 2, ..AgentsFacts::default() }), Some(Dot::Waiting), "a run that waits for the person comes before helpers at work");
        // A refusal and a run: the chip is the refusal's, which is the head of the card.
        let refused = only(AgentsFacts { refused: true, run: true, ..AgentsFacts::default() });
        assert_eq!((refused[0].text.as_str(), refused[0].dot), (refusal[0].text.as_str(), Some(Dot::Danger)));
    }

    #[test]
    fn the_command_that_failed_is_in_the_card_of_the_files_and_is_the_chip_where_no_file_is_offered() {
        let alone = chips(&Facts { error: true, ..Facts::default() });
        assert_eq!(alone.iter().map(|chip| (chip.kind, chip.text.as_str())).collect::<Vec<_>>(), [(Kind::Files, "Error")]);
        let with_files = chips(&Facts { files: 2, error: true, ..Facts::default() });
        assert_eq!(with_files.len(), 1, "one chip for the offers, whatever they are");
        assert_eq!(with_files[0].text, "Files 2", "the number is the files; the command is a row under them in the card");
    }

    #[test]
    fn a_chip_with_a_glyph_or_a_dot_is_wider_by_what_they_take() {
        let plain = Chip { kind: Kind::Files, text: "Files 3".into(), dot: None, lead: false };
        let dotted = Chip { dot: Some(Dot::Waiting), ..plain.clone() };
        let globe = Chip { lead: true, ..plain.clone() };
        assert_eq!(dotted.width(), plain.width() + LEAD);
        assert_eq!(globe.width(), dotted.width(), "the globe of the server's chip takes the room that a dot does");
        let ports = chips(&Facts { ports: Some("127.0.0.1:3000 Open".into()), ..Facts::default() });
        assert!(ports[0].lead, "the server's chip has its globe");
    }

    #[test]
    fn a_goal_is_the_chip_of_the_plan_where_there_is_no_plan() {
        let goal = Facts { goal: true, ..Facts::default() };
        assert_eq!(chips(&goal), vec![Chip { kind: Kind::Plan, text: "Goal".into(), dot: None, lead: false }]);
        let both = Facts { goal: true, plan: PlanFacts::at(1, 3), ..Facts::default() };
        assert_eq!(chips(&both)[0].text, "Plan 1/3", "with a plan the chip is the plan's, and the goal is in its card");
        assert_eq!(chips(&both).len(), 1, "one chip for the two");
    }

    // Mended to the new fact: the chip of the agents is a tab of the card and always says how its helpers stand with one dot (`Working` here); every other chip
    // still has one only where the thing needs the person.
    #[test]
    fn a_dot_is_only_where_the_thing_needs_the_person_and_the_agents_always_have_one() {
        let calm = chips(&Facts { agents: AgentsFacts { started: 2, running: 2, ..AgentsFacts::default() }, plan: PlanFacts::at(1, 2), queued: 1, files: 1, ..Facts::default() });
        assert!(calm.iter().filter(|chip| chip.kind != Kind::Agents).all(|chip| chip.dot.is_none()), "no dot on a count that calls for nothing: {calm:?}");
        assert_eq!(calm.iter().find(|chip| chip.kind == Kind::Agents).map(|chip| chip.dot), Some(Some(Dot::Working)), "the agents say that they are at work");
        let asks = chips(&Facts { agents: AgentsFacts { started: 2, running: 2, asks: true, ..AgentsFacts::default() }, ..Facts::default() });
        assert_eq!(asks[0].dot, Some(Dot::Waiting), "a pane that asks puts the waiting dot on the agents");
    }

    #[test]
    fn a_question_that_the_thread_asks_takes_the_row_away() {
        let asking = Facts { asking: true, ..all_facts() };
        assert!(chips(&asking).is_empty(), "the card that asks is the one thing over the field");
        assert!(plan(&asking, 700.0, None).is_empty());
        assert!(!plan(&all_facts(), 700.0, None).is_empty(), "and the row is back when it is answered");
    }

    #[test]
    fn what_fits_is_all_in_the_row_and_what_does_not_is_folded_into_one_chip_from_the_end() {
        // The busiest of a Thread at rest: three chips, 281 points (the chip of the branch was a fourth, 170 points, before the chain took its place in the bar).
        let rest = Facts { plan: None, agents: AgentsFacts::default(), queued: 0, ..all_facts() };
        let wide = plan(&rest, 1100.0, None);
        assert!(wide.more.is_none() && wide.folded.is_empty(), "everything fits at 1100: {wide:?}");
        assert_eq!(kinds(&wide.chips), [Kind::Files, Kind::Changes, Kind::Ports]);
        let narrow = plan(&rest, 250.0, None);
        assert!(narrow.more.is_some(), "not everything fits in 250 points: {narrow:?}");
        assert_eq!(narrow.more.as_ref().unwrap().text(), format!("+{}", narrow.folded.len()), "the chip says how many it holds");
        // What was folded is what comes last in the order, and nothing is lost or twice.
        let mut again = narrow.chips.clone();
        again.extend(narrow.folded.clone());
        assert_eq!(again, chips(&rest), "the row and what is behind `+N` are all of them, in order");
        assert!(narrow.width() <= 250.0, "what is drawn fits the room: {} of 250", narrow.width());
        assert!(narrow.chips.first().is_some_and(|chip| chip.kind == Kind::Files), "the first chips stay where they are");
    }

    #[test]
    fn at_300_410_700_and_1100_points_the_row_is_one_row_that_fits() {
        // The room is the strip's (fix206, as `foot_chips` takes it): the card's width, which is the pane without the 16 points at each of its sides and no more
        // than the column (780), less the 8 points that the strip keeps at each end. It was the card's whole width while the row stood over the card, flush
        // with its sides; the row is in the strip on the field's top edge now, which keeps 8 points at each end (12 before A1013c), so 16 points less.
        for (pane, show_all) in [(300.0f32, false), (410.0, false), (700.0, true), (1100.0, true)] {
            let room = pane.min(780.0) - 32.0 - 2.0 * crate::chat_ui::foot_chips::STRIP_SIDE;
            for pill in [None, Some(PILL_LEAST)] {
                let row = plan(&all_facts(), room, pill);
                let used = row.width() + pill.map_or(0.0, |pill| pill + GAP);
                assert!(used <= room + 0.5, "at {pane} (pill {pill:?}) the row takes {used} of {room}: {row:?}");
                assert_eq!(row.more.is_some(), !row.folded.is_empty(), "`+N` is there for what is folded, and only then");
                if show_all && pill.is_none() && pane >= 1100.0 {
                    assert!(row.more.is_none(), "everything fits at {pane}: {row:?}");
                }
                if pane < 700.0 {
                    assert!(row.more.is_some(), "at {pane} some chips are folded: {row:?}");
                }
            }
        }
    }

    #[test]
    fn a_row_that_is_given_the_widths_of_the_font_folds_only_what_does_not_fit() {
        // The busiest turn at 410 points has a room of 320. The face sets a letter of a pill at about 5.3 points (the real pills of that turn are 67, 86, 68 and 57 wide, 290 with the three gaps), and the planner's guess
        // is 7.2 a letter, which takes about 30 more and sent `Files 3` behind `+1` where it fitted.
        let four = Facts { changes: None, ports: None, ..all_facts() };
        let guess = plan(&four, 320.0, None);
        assert!(guess.more.is_some(), "the guess does not fit the four pills in 320: {guess:?}");
        let face = |text: &str, lead: bool| 2.0 * SIDE + text.chars().count() as f32 * 5.3 + if lead { LEAD } else { 0.0 };
        let measured = plan_by(&four, 320.0, None, &face);
        assert!(measured.more.is_none() && measured.folded.is_empty(), "the four pills fit in 320 as the face sets them: {measured:?}");
        assert_eq!(kinds(&measured.chips), [Kind::Plan, Kind::Agents, Kind::Queue, Kind::Files]);
        // What does not fit by the face's own widths is still folded from the end.
        let tight = plan_by(&four, 250.0, None, &face);
        assert_eq!(kinds(&tight.chips).len() + tight.folded.len(), 4, "nothing is lost or twice: {tight:?}");
        assert!(!tight.folded.is_empty() && tight.chips.first().is_some_and(|chip| chip.kind == Kind::Plan), "the last are folded: {tight:?}");
    }

    #[test]
    fn a_room_that_holds_nothing_still_has_the_one_chip_that_says_how_many() {
        let row = plan(&all_facts(), 10.0, None);
        assert!(row.chips.is_empty(), "nothing fits");
        assert_eq!(row.more.as_ref().map(More::text).as_deref(), Some("+6"));
        assert_eq!(row.folded.len(), 6);
    }

    #[test]
    fn the_chip_that_holds_the_rest_has_the_waiting_dot_where_a_pane_asks() {
        let facts = Facts { agents: AgentsFacts { started: 1, running: 1, asks: true, ..AgentsFacts::default() }, ..all_facts() };
        let row = plan(&facts, 40.0, None);
        assert_eq!(row.more.as_ref().unwrap().dot, Some(Dot::Waiting), "a pane that asks is not lost behind `+N`");
        // A count that calls for nothing has no dot to carry over to `+N`.
        let calm = plan(&all_facts(), 40.0, None);
        assert_eq!(calm.more.as_ref().unwrap().dot, None, "chips that call for nothing are not a pane that asks");
    }

    #[test]
    fn the_working_line_takes_its_room_out_of_the_row() {
        let rest = Facts { plan: None, agents: AgentsFacts::default(), queued: 0, ..all_facts() };
        // 500 points hold the three chips of a Thread at rest (281) and do not hold them beside a wide line (the chip of the branch was a fourth, and 700 was the room that mattered).
        let alone = plan(&rest, 500.0, None);
        let with_pill = plan(&rest, 500.0, Some(PILL_LEAST + 200.0));
        assert!(with_pill.folded.len() > alone.folded.len(), "a wide working line leaves less of the row: {alone:?} / {with_pill:?}");
    }

    #[test]
    fn one_card_is_open_at_a_time_and_a_press_on_the_open_chip_shuts_it() {
        let mut hold = Hold::default();
        assert_eq!(hold.open(), None);
        hold.toggle(Slot::Chip(Kind::Plan));
        assert!(hold.is_open(Kind::Plan));
        hold.toggle(Slot::Chip(Kind::Agents));
        assert!(hold.is_open(Kind::Agents) && !hold.is_open(Kind::Plan), "another chip takes the card");
        hold.toggle(Slot::Chip(Kind::Agents));
        assert_eq!(hold.open(), None, "the open chip shuts it");
        assert!(!hold.close(), "nothing to shut");
        hold.toggle(Slot::More);
        assert!(hold.close(), "a shut card is told");
    }

    #[test]
    fn a_card_whose_chip_is_gone_is_shut_with_it_and_one_behind_the_fold_stays() {
        let mut hold = Hold::default();
        let row = plan(&all_facts(), 700.0, None);
        hold.toggle(Slot::Chip(Kind::Queue));
        assert!(!hold.keep(&row), "the queue has its chip");
        let without = plan(&Facts { queued: 0, ..all_facts() }, 700.0, None);
        assert!(hold.keep(&without), "the queue went empty: its card is shut");
        assert_eq!(hold.open(), None);
        // A kind that was folded still has its card: it is opened from the card of `+N`.
        let folded = plan(&all_facts(), 120.0, None);
        assert!(folded.has(Kind::Ports) && !folded.chips.iter().any(|chip| chip.kind == Kind::Ports));
        hold.toggle(Slot::Chip(Kind::Ports));
        assert!(!hold.keep(&folded));
        // The card of `+N` is shut where nothing is folded any more.
        hold.toggle(Slot::More);
        assert!(hold.keep(&plan(&all_facts(), 1100.0, None)));
    }

    /// The asks of the panes that the Thread started, as the bar tells them: the pane and the words of its question.
    fn asks(list: &[(u32, &str)]) -> Vec<(u32, String)> {
        list.iter().map(|(pane, words)| (*pane, words.to_string())).collect()
    }

    /// A row that has the chip `Agents` with the dot of a pane that asks.
    fn row_of_an_ask() -> Row {
        plan(&Facts { agents: AgentsFacts { started: 1, running: 1, asks: true, ..AgentsFacts::default() }, ..Facts::default() }, 700.0, None)
    }

    #[test]
    fn a_new_ask_opens_the_card_of_the_agents_in_the_place_of_the_card_that_was_open_and_a_known_one_opens_nothing() {
        let (mut hold, row) = (Hold::default(), row_of_an_ask());
        hold.toggle(Slot::Chip(Kind::Plan));
        assert!(hold.ask(&asks(&[(4, "Run the tests?")]), &row, false), "an ask that the row has not seen opens the card");
        assert!(hold.is_open(Kind::Agents) && !hold.is_open(Kind::Plan), "in the place of the card that was open");
        assert!(hold.close(), "the person shuts it");
        assert!(!hold.ask(&asks(&[(4, "Run the tests?")]), &row, false), "the same ask opens nothing again");
        assert_eq!(hold.open(), None, "and the card that gave way is not brought back");
        // Another pane that asks, and the same pane asking something else, are new asks.
        assert!(hold.ask(&asks(&[(4, "Run the tests?"), (5, "Which folder?")]), &row, false), "another pane asks");
        assert!(hold.close());
        assert!(hold.ask(&asks(&[(4, "Run the tests?"), (5, "And this?")]), &row, false), "the same pane asks something else");
    }

    #[test]
    fn a_pane_that_stops_asking_is_forgotten_so_that_asking_again_is_a_new_ask() {
        let (mut hold, row) = (Hold::default(), row_of_an_ask());
        assert!(hold.ask(&asks(&[(4, "Run the tests?")]), &row, false));
        hold.close();
        assert!(!hold.ask(&asks(&[]), &row, false), "nothing asks: nothing opens");
        assert!(hold.ask(&asks(&[(4, "Run the tests?")]), &row, false), "the same words from the same pane, after it was answered, are a new ask");
    }

    #[test]
    fn where_something_else_stands_over_the_field_a_new_ask_waits_unseen_and_opens_in_the_first_frame_that_it_can() {
        let (mut hold, row) = (Hold::default(), row_of_an_ask());
        assert!(!hold.ask(&asks(&[(4, "Run the tests?")]), &row, true), "the Thread's own question is the one thing over the field");
        assert_eq!(hold.open(), None);
        assert!(!hold.ask(&asks(&[(4, "Run the tests?")]), &row, true), "and it waits as long as that stands");
        assert!(hold.ask(&asks(&[(4, "Run the tests?")]), &row, false), "the ask was never seen, so it opens when the field is free");
        // An ask that ended while it waited is gone and has nothing to open.
        let mut hold = Hold::default();
        assert!(!hold.ask(&asks(&[(4, "Run the tests?")]), &row, true));
        assert!(!hold.ask(&asks(&[]), &row, false));
    }

    #[test]
    fn an_ask_is_not_taken_as_seen_while_its_chip_is_not_in_the_row() {
        let mut hold = Hold::default();
        let none = plan(&Facts::default(), 700.0, None);
        assert!(!hold.ask(&asks(&[(4, "Run the tests?")]), &none, false), "no chip, no card");
        assert!(hold.ask(&asks(&[(4, "Run the tests?")]), &row_of_an_ask(), false), "the chip comes: the ask is new to the row");
    }
}

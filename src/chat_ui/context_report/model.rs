//! What the report of the context says, as plain values: the figures, each part with what is known of it, the notes that say why something is missing or not to be trusted as it stands, and the turns of
//! this Thread as the window shows them. It is made of what the Thread holds (a snapshot of `chat::parts`, the agent's totals, the rows) and of nothing else, in one place, so that a test reads it
//! with no window and the drawing (`draw.rs`) only lays it out.
//!
//! Three things are kept apart, because they are not the same count: what the agent said of its window (the snapshot and the totals: `Shape`), what the agent listed under a part (`Line`), and what
//! this Thread's own rows weigh by Cursio's estimate (`Turns`, which is never added to the first and is always said to be an estimate of what is shown here).

use crate::chat;
use crate::chat::parts::{
    Fresh, Held, Kind, Known, Measure, Scope, Snapshot,
    figures::{Shape, Slice},
    local::{Estimate, Piece, Turn},
};
use crate::chat_ui::cursor::tray::{Gap, Look, Parts, caption_of, counted_by, tenths_words, words_of};

/// How many items of a part the report draws: the rest are counted and said (`Part::hidden`), so that a part that lists hundreds of files is a screen and not a wall.
pub(in crate::chat_ui) const MOST_LINES: usize = 40;
/// How many turns the report draws at first, and how many more each `Show more` adds.
pub(in crate::chat_ui) const FIRST_TURNS: usize = 12;
pub(in crate::chat_ui) const MORE_TURNS: usize = 25;
/// From how full a window the report points at the largest part.
pub(in crate::chat_ui) const CALLOUT_FROM: u64 = 80;

/// One thing that a part lists: a file, a tool, a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Line {
    pub id: String,
    pub name: String,
    /// Where it is from (a path, a server): what the agent said of it, and nothing read from the disk.
    pub detail: Option<String>,
    /// Its count, where the agent gave one.
    pub value: Option<String>,
    pub kind: Kind,
}

/// A part of the context as the report has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Part {
    pub id: String,
    pub name: String,
    pub tokens: u64,
    pub value: String,
    /// Its share as it is written, and in tenths of a percent: of the window where that is known, else of what was counted (`Shape::share_tenths`).
    pub share: String,
    pub tenths: u64,
    /// What it is, in a sentence: the same for every agent.
    pub explain: String,
    /// Who counted it: the agent or Cursio, and whether it is an estimate.
    pub counted: String,
    /// The part of the total that no category covers, made here.
    pub residual: bool,
    pub lines: Vec<Line>,
    /// How many more things the agent listed than the report draws.
    pub hidden: usize,
}

/// What the report has to say besides the figures: why something is missing, or not to be taken at its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Banner {
    /// The agent says how much its context holds and nothing of what it is made of, and cannot be asked.
    Totals,
    /// The agent can say it, and has not been asked in this Thread.
    NotAsked,
    /// The parts are from before the last message of the Thread.
    Older,
    /// The question is out.
    Asking,
    /// The question came to nothing.
    Failed,
    /// The counts that were said disagree: the parts come from more than one measurement.
    Conflict,
    /// The agent listed only some of what is in the context.
    Partial,
    /// The context is past the window.
    Over,
    /// The agent has not said how big its window is: the shares are of what was counted.
    NoWindow,
}

impl Banner {
    /// The sentence, with the name of the agent where it speaks of it. The notes that ask say what is so in the words of the tray's own line (`Gap::words`), and the link beside them says what it does.
    pub fn words(self, who: &str) -> String {
        match self {
            Banner::Totals => tr_f!("{agent} says how much its context holds, not what it is made of. Below is an estimate from this Thread's own messages.", agent = who),
            Banner::NotAsked => Gap::NotAsked.words(),
            Banner::Older => Gap::Older.words(),
            Banner::Asking => tr_f!("Asking {agent} for the breakdown\u{2026}", agent = who),
            Banner::Failed => Gap::Failed.words(),
            Banner::Conflict => tr!("The agent's own counts disagree a little, so the parts may not add up exactly.").to_string(),
            Banner::Partial => tr!("The agent listed only some of what is in the context.").to_string(),
            Banner::Over => tr!("The context is past its window.").to_string(),
            Banner::NoWindow => tr!("The agent has not said how big its window is: shares are of what was counted.").to_string(),
        }
    }

    /// Whether it asks for care (a warning) and not only says what is so.
    pub fn warns(self) -> bool {
        matches!(self, Banner::Failed | Banner::Conflict | Banner::Over)
    }

    /// Whether the agent is asked again from the note itself (`Get breakdown`, `Update`, `Try again`), where it can be asked: the link of the tray's own line for the same three.
    pub fn asks(self) -> bool {
        matches!(self, Banner::NotAsked | Banner::Older | Banner::Failed)
    }
}

/// The largest part that the agent counted, pointed at once the window is nearly full.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Callout {
    pub id: String,
    pub name: String,
    pub value: String,
    pub share: String,
}

/// What the report says of the context, apart from the turns.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::chat_ui) struct Report {
    pub shape: Shape,
    pub parts: Vec<Part>,
    /// Categories that the agent named and gave no count: shown as not counted, never as nothing.
    pub unnamed: Vec<String>,
    pub banners: Vec<Banner>,
    pub callout: Option<Callout>,
    /// Where the figures are from, in one line.
    pub caption: String,
    /// What the figures are for: the whole window, or only this Thread's own messages.
    pub scope: String,
    /// Whether any figure is an estimate.
    pub estimated: bool,
    /// Whether there are parts to list (a snapshot that is from now) or only totals.
    pub parts_known: bool,
    /// When the snapshot was made, in the wall clock's milliseconds: none for totals.
    pub at: Option<u64>,
}

impl Report {
    /// What is free of the window, written for a line of the report: none where the agent said none, or where it would read as the window itself (`chat::left_of_window`).
    pub fn free_words(&self) -> Option<String> {
        let free = self.shape.free_apart()?;
        match self.shape.window {
            Some(window) => chat::left_of_window(free, window),
            None => Some(chat::compact(free)),
        }
    }

    /// Whether the header has the button that asks the agent again: where there are parts, and no note carries the link that asks. The sheet has one place to ask and not two, and a report of totals has
    /// its note for it.
    pub fn refreshes(&self) -> bool {
        self.parts_known && !self.banners.iter().any(|banner| banner.asks())
    }
}

/// When the figures were measured, as the header of the report says it beside where they are from (`just now`, `5m ago`, `2h ago`): `at` is `Report::at` and `now` the clock of the window. None for
/// figures that carry no moment (an agent's totals say none). A moment that is ahead of this clock (two clocks that differ) is just now.
pub(in crate::chat_ui) fn moment_words(at: Option<u64>, now: std::time::SystemTime) -> Option<String> {
    let then = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_millis(at?))?;
    Some(crate::elapsed::ago_at(now, then))
}

/// What a part is, in a sentence; the same for each agent that has it. The agent's own parts say who reported them.
pub(in crate::chat_ui) fn explain_of(id: &str, residual: bool, who: &str) -> String {
    let words: &str = match id {
        Known::SYSTEM_PROMPT => tr!("The agent's built-in instructions, sent with every request."),
        Known::TOOLS => tr!("The definitions of the tools the agent can call, sent with every request."),
        Known::RULES => tr!("Rules and instruction files that the agent loads."),
        Known::SKILLS => tr!("Skills that the agent has loaded."),
        Known::MCP => tr!("Tools and resources of connected MCP servers, and tools that the agent adds as it goes."),
        Known::SUBAGENTS => tr!("The definitions of the subagents that the agent can start."),
        Known::SUMMARIZED => tr!("Older turns that were summed up to make room."),
        Known::CONVERSATION => tr!("Your messages, the agent's replies and the results of tools that are still in the context."),
        Known::OTHER if residual => tr!("What the total holds and no part names: the agent did not break it down."),
        Known::OTHER => tr!("What the agent counts under no other part."),
        _ => return tr_f!("A part that {agent} reports for itself.", agent = who),
    };
    words.to_string()
}

/// The lines that a part lists, bounded: the report draws `MOST_LINES` and says how many more there were.
fn lines_of(snapshot: &Snapshot, id: &str) -> (Vec<Line>, usize) {
    let all: Vec<Line> = snapshot
        .categories
        .iter()
        .filter(|category| category.id == id)
        .flat_map(|category| category.items.iter())
        .map(|item| Line { id: item.id.clone(), name: item.name.clone(), detail: item.detail.clone(), value: item.tokens.map(chat::compact), kind: item.kind })
        .collect();
    let hidden = all.len().saturating_sub(MOST_LINES);
    (all.into_iter().take(MOST_LINES).collect(), hidden)
}

/// The largest part that the agent counted, once the window is `CALLOUT_FROM` percent full or more. A window that is not known has none: nothing is full of nothing.
pub(in crate::chat_ui) fn callout_of(shape: &Shape) -> Option<Callout> {
    if !(shape.percent()? >= CALLOUT_FROM) {
        return None;
    }
    let largest = shape.largest()?;
    Some(Callout { id: largest.id.clone(), name: words_of(&largest.id, &largest.name), value: chat::compact(largest.tokens), share: tenths_words(shape.share_tenths(largest.tokens)) })
}

/// The report for what the Thread holds: `held` the snapshot of the parts (current or older), `window` the size of the ring's window where the agent said it, `who` the agent, `door` whether it can be
/// asked and `look` how the last question stands.
pub(in crate::chat_ui) fn report_of(held: Option<&Held>, usage: Option<&chat::Usage>, who: &str, door: Parts, look: Look) -> Report {
    let window = usage.map(|usage| usage.size).filter(|size| *size > 0);
    let older = held.is_some_and(|held| held.fresh == Fresh::Older);
    // The parts of a snapshot are listed even where it is older: the report shows what was said, as it was said, and says that it is from before.
    let snapshot = held.map(|held| held.snapshot.as_ref());
    let shape = match snapshot {
        Some(snapshot) => Shape::of(snapshot, window),
        None => totals_shape(usage),
    };
    let parts: Vec<Part> = match snapshot {
        Some(snapshot) => shape
            .slices
            .iter()
            .map(|slice| {
                let (lines, hidden) = lines_of(snapshot, &slice.id);
                Part {
                    id: slice.id.clone(),
                    name: words_of(&slice.id, &slice.name),
                    tokens: slice.tokens,
                    value: chat::compact(slice.tokens),
                    share: tenths_words(shape.share_tenths(slice.tokens)),
                    tenths: shape.share_tenths(slice.tokens),
                    explain: explain_of(&slice.id, slice.residual, who),
                    counted: if slice.residual { tr!("Worked out here from the total").to_string() } else { counted_by(slice.measure, who) },
                    residual: slice.residual,
                    lines,
                    hidden,
                }
            })
            .collect(),
        None => Vec::new(),
    };
    let parts_known = snapshot.is_some();
    let mut banners = Vec::new();
    if !parts_known {
        banners.push(match (door, look) {
            (Parts::No, _) => Banner::Totals,
            (Parts::Row { .. }, Look::Asking) => Banner::Asking,
            (Parts::Row { .. }, Look::Failed) => Banner::Failed,
            (Parts::Row { .. }, Look::Idle) => Banner::NotAsked,
        });
    } else {
        if older {
            banners.push(Banner::Older);
        }
        match look {
            Look::Asking => banners.push(Banner::Asking),
            Look::Failed => banners.push(Banner::Failed),
            Look::Idle => {}
        }
        if shape.conflict {
            banners.push(Banner::Conflict);
        }
        if snapshot.is_some_and(|snapshot| snapshot.partial) {
            banners.push(Banner::Partial);
        }
    }
    if shape.over {
        banners.push(Banner::Over);
    }
    if shape.window.is_none() && shape.total > 0 {
        banners.push(Banner::NoWindow);
    }
    let callout = if older || !parts_known { None } else { callout_of(&shape) };
    let source = snapshot.map(|snapshot| snapshot.source);
    let caption = match source {
        Some(source) => caption_of(source, shape.estimated, who),
        None if usage.is_some_and(|usage| usage.counted()) => tr_f!("Counted by {agent}", agent = who),
        None => tr!("Nothing has been counted yet").to_string(),
    };
    let scope = match snapshot.map(|snapshot| snapshot.scope) {
        Some(Scope::Thread) => tr!("Counted for this Thread's own messages only").to_string(),
        _ => tr!("Counted for the whole context window").to_string(),
    };
    Report { estimated: shape.estimated, unnamed: shape.unnamed.clone(), shape, parts, banners, callout, caption, scope, parts_known, at: snapshot.map(|snapshot| snapshot.at).filter(|at| *at > 0) }
}

/// The id of the section that holds the turns of the Thread where the agent said no parts.
pub(in crate::chat_ui) const THREAD: &str = "thread";

/// The id of the one piece that a totals-only ring has: what the agent counted as used, with no part named.
pub(in crate::chat_ui) const USED: &str = "used";

/// The shape of what the agent said when it said only totals: the count against the window, as one piece that is not any part (`USED`).
fn totals_shape(usage: Option<&chat::Usage>) -> Shape {
    let Some(usage) = usage else { return Shape::default() };
    let slices = if usage.counted() { vec![Slice { id: USED.to_string(), name: String::new(), tokens: usage.used, measure: Measure::Reported, items: 0, residual: false }] } else { Vec::new() };
    Shape {
        window: (usage.size > 0).then_some(usage.size),
        total: usage.used,
        said: usage.counted().then_some(usage.used),
        free: (usage.size > 0 && usage.counted()).then(|| usage.size.saturating_sub(usage.used)),
        over: usage.size > 0 && usage.used > usage.size,
        slices,
        ..Shape::default()
    }
}

/// One turn of the Thread as the report shows it: its number, what it weighs by the estimate, and the biggest things in it with a short look at each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct TurnLine {
    pub n: u32,
    pub tokens: u64,
    pub value: String,
    /// What the person asked, cut short: the first piece of the turn that is theirs.
    pub heading: Option<String>,
    pub pieces: Vec<PieceLine>,
    pub files: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct PieceLine {
    pub kind: Kind,
    /// Who or what it is, in a word (`You`, `Agent`, `Thinking`, `Tool`).
    pub who: String,
    pub text: String,
    pub value: String,
}

/// The word for who a piece is from.
pub(in crate::chat_ui) fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::User => tr!("You"),
        Kind::Agent => tr!("Agent"),
        Kind::Thought => tr!("Thinking"),
        Kind::Tool => tr!("Tool"),
        _ => tr!("Other"),
    }
}

fn turn_line(turn: &Turn) -> TurnLine {
    let tokens = turn.sum.tokens();
    let piece = |piece: &Piece| PieceLine { kind: piece.kind, who: kind_words(piece.kind).to_string(), text: piece.name.clone(), value: chat::compact(piece.tokens) };
    TurnLine {
        n: turn.n,
        tokens,
        value: chat::compact(tokens),
        heading: turn.pieces.iter().find(|piece| piece.kind == Kind::User).map(|piece| piece.name.clone()).filter(|text| !text.is_empty()),
        pieces: turn.pieces.iter().map(piece).collect(),
        files: turn.sum.files,
    }
}

/// The turns of the Thread for the report, the latest first, and what the ones that are not listed come to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Turns {
    pub lines: Vec<TurnLine>,
    /// How many turns older than the ones listed there were, and what they weigh together: the estimate keeps only the last ones in full (`local::MOST_TURNS`).
    pub earlier: u32,
    pub earlier_value: Option<String>,
    /// What all the rows of the Thread weigh by the estimate.
    pub total: u64,
}

pub(in crate::chat_ui) fn turns_of(estimate: &Estimate) -> Turns {
    let earlier_tokens = estimate.earlier.tokens();
    Turns {
        lines: estimate.turns.iter().rev().map(turn_line).collect(),
        earlier: estimate.earlier_turns,
        earlier_value: (estimate.earlier_turns > 0).then(|| chat::compact(earlier_tokens)),
        total: estimate.tokens(),
    }
}

/// What the estimate says of the Thread's own messages, in one line for a totals-only report: `About 9.1k tokens in 14 turns, as the Thread shows them`.
pub(in crate::chat_ui) fn estimate_words(turns: &Turns) -> Option<String> {
    let count = u64::from(turns.earlier) + turns.lines.len() as u64;
    (count > 0).then(|| tr_n!(count, "About {tokens} tokens in {n} turn, as this Thread shows them", "About {tokens} tokens in {n} turns, as this Thread shows them", tokens = chat::compact(turns.total)))
}

/// The figures of the summary, written: `253.2k of 300k tokens`, and the share beside it.
pub(in crate::chat_ui) fn summary_words(report: &Report) -> (String, Option<String>) {
    let shape = &report.shape;
    let tilde = if report.estimated { "~" } else { "" };
    let used = match shape.window {
        Some(window) => tr_f!("{approx}{used} of {window} tokens", approx = tilde, used = chat::compact(shape.total), window = chat::compact(window)),
        None => tr_f!("{approx}{used} tokens", approx = tilde, used = chat::compact(shape.total)),
    };
    (used, shape.tenths().map(|tenths| tr_f!("{share} full", share = tenths_words(tenths))))
}

#[cfg(test)]
mod tests;

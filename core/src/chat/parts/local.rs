//! What the rows of a Thread weigh, counted here for an agent that says only how full its window is.
//!
//! A provider that gives a total gives no way to tell what its window holds, and this window does not know what the program put there besides the words that went to and fro. So nothing here is the
//! window's. It is a count of what the Thread SHOWS: what the person said, what the agent said and thought, and what its calls printed, at about four bytes to a token, by the turn each was said in. It
//! says that it is an estimate and of what, it is never set against the window or added to what the provider said, and it makes no category of what it cannot see (the system prompt, the tools the agent
//! was given, the files that went along with a message): those are counted as the files that were attached, and not as tokens. A call that printed more than the Thread keeps of it is counted by what is kept,
//! so a long output makes this a count of at least that much.
//!
//! It is made from the rows that are in the Thread, once, when the report asks (`Rows::memo_for` keeps it for as long as the rows do not change), and never while a person types or points.

use super::Kind;
use crate::chat::{Detail, Item, Tool};
use crate::graphemes;

/// How many bytes of text are taken for a token. It is the usual rule of thumb for prose and code, and a rough one: the report says that it is an estimate.
pub const BYTES_PER_TOKEN: u64 = 4;

/// How many turns are kept one by one. What is older is summed (`Estimate::earlier`), so that the total stays whole and the list stays short.
pub const MOST_TURNS: usize = 200;

/// How many of its largest contributions a turn names.
pub const MOST_PIECES: usize = 6;

/// How many characters of a message or a call a name of a contribution holds.
pub const PREVIEW: usize = 90;

/// How many tokens a count of bytes is: rounded up, so that a word is never none.
pub fn tokens_of(bytes: usize) -> u64 {
    (bytes as u64).div_ceil(BYTES_PER_TOKEN)
}

/// What one kind of row came to: its tokens and how many rows it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    pub tokens: u64,
    pub rows: u32,
}

impl Sum {
    fn add(&mut self, tokens: u64) {
        self.tokens = self.tokens.saturating_add(tokens);
        self.rows = self.rows.saturating_add(1);
    }

    fn merge(&mut self, other: Sum) {
        self.tokens = self.tokens.saturating_add(other.tokens);
        self.rows = self.rows.saturating_add(other.rows);
    }
}

/// What the rows of a stretch of the Thread came to, by who said them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// What the person said.
    pub user: Sum,
    /// What the agent said.
    pub agent: Sum,
    /// What the agent thought, where the Thread shows it.
    pub thought: Sum,
    /// What the calls were and printed, as far as the Thread keeps it.
    pub tool: Sum,
    /// How many files went along with the person's messages. Their words are not here, so this is a count of files and not of tokens.
    pub files: u32,
}

impl Totals {
    pub fn tokens(&self) -> u64 {
        [self.user, self.agent, self.thought, self.tool].iter().fold(0u64, |all, sum| all.saturating_add(sum.tokens))
    }

    fn merge(&mut self, other: &Totals) {
        self.user.merge(other.user);
        self.agent.merge(other.agent);
        self.thought.merge(other.thought);
        self.tool.merge(other.tool);
        self.files = self.files.saturating_add(other.files);
    }
}

/// One thing a turn held that is named in the report: what it was (a bounded preview of words the Thread shows) and what it comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub kind: Kind,
    pub name: String,
    pub tokens: u64,
}

/// A turn of the Thread: the first row that the person or the agent began it with, to the footer that ended it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// Its number as the person counts the turns of the Thread, from 1.
    pub n: u32,
    pub sum: Totals,
    /// The largest of what it held, in the order that it was said.
    pub pieces: Vec<Piece>,
}

impl Turn {
    fn keep(&mut self, piece: Piece) {
        self.pieces.push(piece);
        if self.pieces.len() > MOST_PIECES
            && let Some(smallest) = self.pieces.iter().enumerate().min_by_key(|(_, piece)| piece.tokens).map(|(at, _)| at)
        {
            self.pieces.remove(smallest);
        }
    }
}

/// What the rows of a Thread weigh, by turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    /// The last turns, oldest first, with their numbers.
    pub turns: Vec<Turn>,
    /// How many turns came before those and are only summed.
    pub earlier_turns: u32,
    pub earlier: Totals,
}

impl Estimate {
    /// The count of the rows of a Thread. Rows that are no part of what the agent was told (a note of the window's, a checkpoint, a card of git) are not counted, and a message that waits for
    /// its turn is not yet.
    pub fn of(rows: &[Item]) -> Estimate {
        let mut all: Vec<Turn> = Vec::new();
        let mut open = false;
        for item in rows {
            let (kind, name, tokens, files) = match item {
                Item::User { queued: true, .. } => continue,
                Item::User { text, files, .. } => (Kind::User, preview(text), tokens_of(text.len()), files.len()),
                Item::Said(text) => (Kind::Agent, preview(text), tokens_of(text.len()), 0),
                Item::Thought(text) => (Kind::Thought, preview(text), tokens_of(text.len()), 0),
                Item::Tool(tool) => (Kind::Tool, preview(&tool.title), tokens_of(bytes_of(tool)), 0),
                Item::Footer { .. } => {
                    open = false;
                    continue;
                }
                _ => continue,
            };
            // A message of the person begins a turn, unless it goes into the turn that goes on before the agent has said anything of it (two messages in a row).
            let begins = !open || (kind == Kind::User && all.last().is_some_and(|turn| turn.sum.agent.rows + turn.sum.thought.rows + turn.sum.tool.rows > 0));
            if begins {
                let n = all.last().map_or(1, |turn| turn.n.saturating_add(1));
                all.push(Turn { n, ..Turn::default() });
                open = true;
            }
            let Some(turn) = all.last_mut() else {
                continue;
            };
            match kind {
                Kind::User => turn.sum.user.add(tokens),
                Kind::Agent => turn.sum.agent.add(tokens),
                Kind::Thought => turn.sum.thought.add(tokens),
                _ => turn.sum.tool.add(tokens),
            }
            turn.sum.files = turn.sum.files.saturating_add(files as u32);
            turn.keep(Piece { kind, name, tokens });
        }
        let cut = all.len().saturating_sub(MOST_TURNS);
        let mut earlier = Totals::default();
        for turn in &all[..cut] {
            earlier.merge(&turn.sum);
        }
        Estimate { turns: all.split_off(cut), earlier_turns: cut as u32, earlier }
    }

    /// Everything that was counted, the turns that are only summed too.
    pub fn totals(&self) -> Totals {
        let mut all = self.earlier;
        for turn in &self.turns {
            all.merge(&turn.sum);
        }
        all
    }

    pub fn tokens(&self) -> u64 {
        self.totals().tokens()
    }

    /// Nothing was said in the Thread that is counted.
    #[cfg(any(test, test_support))]
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty() && self.earlier_turns == 0
    }
}

/// How many bytes of words a call has in the Thread: its headline, what it was given, what it is for, and what it printed (all of it where the Thread has all, else what is kept).
fn bytes_of(tool: &Tool) -> usize {
    let said = |details: &[Detail]| -> usize {
        details
            .iter()
            .map(|detail| match detail {
                Detail::Output(line) | Detail::File(line) | Detail::Added(line) | Detail::Removed(line) | Detail::Same(line) => line.len().saturating_add(1),
                _ => 0,
            })
            .fold(0usize, usize::saturating_add)
    };
    let printed = if tool.whole.is_empty() { said(&tool.details) } else { said(&tool.whole) };
    tool.title.len().saturating_add(tool.args.as_ref().map_or(0, String::len)).saturating_add(tool.purpose.as_ref().map_or(0, String::len)).saturating_add(printed)
}

/// The first line of some words, cut to what a name holds, with an ellipsis where it was cut.
fn preview(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let head = graphemes::head(line, PREVIEW);
    if head.len() < line.len() { format!("{}\u{2026}", head.trim_end()) } else { head.to_string() }
}

#[cfg(test)]
mod tests;

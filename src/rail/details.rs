//! The details of a card: how the agent got where it stands, which is for the person who asks and not for the one who glances. A card is about the project and
//! the agent's answer; the model and its effort, what the session cost, and what the turn did and thought (the reads, the edits, the thoughts) stand behind ONE
//! row that opens, with a key of its own, and are never the first thing a card says. What the person must be told whatever they asked for (that the state is a
//! guess from the screen, why Cursio cannot see how the agent is, what the agent asks) is not in here: those stay on the card.
//!
//! This is the data of it, with no window: which lines the details have for an agent, and how tall the row is open and shut. `rail_ui::details` draws them.

use super::Agent;

/// How tall a line of the details is, in points: the second line of a card (`FACTS`), the quiet 11 points on a line of 16.
pub const LINE: f64 = super::FACTS;

/// One line of the details.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    /// What it does now and what its turn has done: `Reading rail.rs \u{b7} 3 reads, 1 thought`.
    Doing,
    /// What its Thread runs on: the model, and its effort after a middle dot.
    Model,
    /// What the session cost, in dollars where it was told in dollars (`Agent::cost_words`).
    Cost,
}

impl Detail {
    /// What it is called in a report of the rail, and in the name that a script knows its line by.
    pub fn name(self) -> &'static str {
        match self {
            Detail::Doing => "doing",
            Detail::Model => "model",
            Detail::Cost => "cost",
        }
    }

    /// What the line is, in the words of the window.
    pub fn label(self) -> &'static str {
        match self {
            Detail::Doing => tr!("Doing"),
            Detail::Model => tr!("Model"),
            Detail::Cost => tr!("Cost"),
        }
    }
}

/// The lines of the details of `agent`, in the order they are read. `doing` is what the turn is doing and has done, where the card does not say it as its
/// own line already (`blocks_of`): a card that has nothing else to tell, because the agent has said nothing yet, keeps it in the body, where it is the
/// answer to what the person looks at the card for. Nothing for a line that is not known, and so no row at all for an agent that tells none.
pub fn rows_of(agent: &Agent, doing: Option<String>) -> Vec<(Detail, String)> {
    let mut rows = Vec::new();
    rows.extend(doing.map(|words| (Detail::Doing, words)));
    rows.extend(agent.how.as_deref().map(str::trim).filter(|how| !how.is_empty()).map(|how| (Detail::Model, how.to_string())));
    rows.extend(agent.cost_words().map(|cost| (Detail::Cost, cost)));
    rows
}

/// How tall the row of the details is: the row that opens, and under it a line for each when it is open.
pub fn height(rows: usize, open: bool) -> f64 {
    super::ACTIVITY + if open { LINE * rows as f64 } else { 0.0 }
}

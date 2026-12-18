//! The overflow of a card and the details in it: how the agent got where it stands, which is for the person who asks and not for the one who glances. A card is about the project and
//! the agent's answer; the model and its effort, what the session cost, and what the turn did and thought (the reads, the edits, the thoughts) stand behind the ONE
//! button at the end of the head that opens the overflow, with a key of its own, and are never the first thing a card says. What the person must be told whatever they asked for (that the state is a
//! guess from the screen, why Cursio cannot see how the agent is, what the agent asks) is not in here: those stay on the card.
//!
//! The overflow lists what can be done with the card (`Act`) and, under it, the details. It is nothing while it is shut: a card has no row, no foot and no button for any of it.
//!
//! This is the data of it, with no window: which acts and which lines the overflow has for an agent, and how tall it is open. `rail_ui::more` draws them.

use super::{Agent, Tool};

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

/// One thing the overflow of a card lists to do, in the order of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Shows the pane of the agent in the window: what a press on the head does too, and `Enter` while nothing is written.
    Open,
    /// Takes what the agent did off the rail.
    Seen,
    /// Tells the agent to stop what it is doing.
    Stop,
    /// Keeps the agent's tile at the top of the rail.
    Pin,
    /// Keeps the agent from pulling the rail open.
    Mute,
    /// How the whole rail is ordered.
    Order,
    /// Puts the whole rail away until more agents need the person.
    Away,
}

/// How tall a row of acts is, in points: a row of a list in the card (`KID_ROW`, the one anatomy of such a row).
pub const ACT: f64 = super::KID_ROW;

/// The room between the last act and the first line of the details under it.
pub const GAP: f64 = 6.0;

/// What the overflow of `agent`'s card lists to do: what the capsule used to hold (to open the pane, to mark what it did as seen, to stop it, in the order of `tools_of`), and what was done to the
/// agent's place on the rail, which every card has (the pin, the mute, the order of the rail and putting the rail away). An agent outside Cursio and the entry of a computer that cannot be reached
/// have no pane to open, to stop or to mark: they have the last four.
pub fn acts_of(agent: &Agent) -> Vec<Act> {
    let tools = super::tools_of(agent);
    let mut acts = Vec::new();
    for (tool, act) in [(Tool::Open, Act::Open), (Tool::Seen, Act::Seen), (Tool::Stop, Act::Stop)] {
        if tools.contains(&tool) {
            acts.push(act);
        }
    }
    acts.extend([Act::Pin, Act::Mute, Act::Order, Act::Away]);
    acts
}

/// How tall the open overflow is: a row for each act and, set a little apart under them, a line for each of the details.
pub fn height(acts: usize, rows: usize) -> f64 {
    ACT * acts as f64 + if rows > 0 { GAP + LINE * rows as f64 } else { 0.0 }
}

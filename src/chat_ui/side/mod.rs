//! A SIDE: a question asked BESIDE a Thread, in a copy of its session that only reads (`build48_side_thread`, research14 idea t02; speculative and
//! removable, it lands after the alpha's tag). The agent that answers has the Thread's context, because the side is a fork of the Thread's session
//! (`session/fork`, the same way `Fork` and `Continue in a copy` begin one); nothing it says or does is added to the Thread, and the Thread's
//! engine, log, field and checkpoints are never touched. Closing the card ends the side's program and nothing of it is left anywhere in the Thread.
//!
//! What keeps a side to reading is not one thing, so that no one thing has to be right:
//! - the CARD of the agent names the one mode in which it changes nothing (`vendors::side`), and an agent with none has no side at all;
//! - the ENGINE (`cursio acp --side ID=VALUE`) asks for that mode first and says nothing to the agent before the agent has taken it, and ends the
//!   side with the reason when it does not (`acp::engine`, `hold_for_side`);
//! - the LINE that starts the side has every power word of the agent's card taken out and `--approve ask --tools none` put in (`line`);
//! - the WINDOW refuses every question the agent asks of the person (`phase::refusal`), which is what holds an agent whose read-only mode still asks.
//!
//! Here: `offer` (whether a Thread may have a side now, and what starts it), `line` (that start line), `phase` (the states a side goes through, as
//! data) and, for the card that shows it, `card`.

// The data comes first and the card that reads it second (the next commit of the pack), so for one commit nothing in here is read by the window.
#![allow(dead_code, unused_imports)]

mod line;
mod offer;
mod phase;

pub(crate) use offer::{Plan, Thread, Why, offer};
pub(crate) use phase::{Phase, STARTS_WITHIN, Seen, refusal, step};

#[cfg(test)]
mod tests;

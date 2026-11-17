//! A REVIEW of a turn by ANOTHER agent, one button after the turn: the diff and the person's request go to a side Thread of another agent, and its verdict comes back
//! as a card. It is no race: ONE reviewer, asked by the person, once for a turn, and never started by itself.
//!
//! The button `Review with…` stands in the strip under the last answer of a turn that is over and changed a file or said code (`offer::has_something`); it opens
//! the list of the agents that are ready, as the first screen counts them (`welcome::plan::readiness`), with the Thread's own agent last and marked `same agent`
//! (`menu`). What is then done is the Side Thread's own work (`chat_ui::side`): the reviewer is a fresh session of the chosen agent, held to the way that its card
//! says only reads (`vendors::side`), with every question it asks answered no; what it is given is the one brief of `brief`, and what comes back is ONE card under
//! the turn (`card`), which is no message of the person and never enters the agent's own session.
//!
//! Here: `offer` (what is listed, and whether a turn has anything to review: data), `menu` (the list), `slot` (what a Thread holds of its reviews and the
//! doors into them), `brief` (the one text that goes to the reviewer, made by one pure function), `gather` (what the window reads of a turn for it), `line` (the line that
//! starts the reviewer, held to reading), `run` (one review that goes on: the reviewer's pane and what it is told), `verdicts` (the cards, as data, by the turn each is under),
//! `kept` (the cards in a file of the session, so that they come back) and `card` (the card as it is drawn under the turn, and what its buttons do).

use super::*;

mod brief;
mod card;
mod gather;
mod kept;
mod line;
mod menu;
mod offer;
mod run;
mod slot;
mod verdicts;

pub(in crate::chat_ui) use card::under as review_cards;
pub(crate) use kept::forget;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use kept::use_test_dir;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use verdicts::{State, Verdict};
pub(crate) use line::review_line;
pub(crate) use offer::{Candidate, in_order};
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use run::Outcome;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use slot::Source;
pub(in crate::chat_ui) use slot::Slot;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod brief_tests;
#[cfg(test)]
mod gather_tests;
#[cfg(test)]
mod line_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod card_tests;
#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod verdicts_tests;
#[cfg(test)]
mod once_tests;
#[cfg(test)]
mod menu_words_tests;

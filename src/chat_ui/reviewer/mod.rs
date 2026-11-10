//! A REVIEW of a turn by ANOTHER agent, one button after the turn (`build235_review_with_another_agent`, the owner's answer to the form `queue_ideas`, A703:
//! "Ревью другим агентом одной кнопкой после хода: diff и запрос уходят в боковой Thread, вердикт — карточкой (не гонка агентов)"). It is no race: ONE reviewer,
//! asked by the person, once for a turn, and never started by itself.
//!
//! The button `Review with…` stands in the strip under the last answer of a turn that is over and changed a file or said code (`offer::has_something`); it opens
//! the list of the agents that are ready, as the first screen counts them (`welcome::plan::readiness`), with the Thread's own agent last and marked `same agent`
//! (`menu`). What is then done is the Side Thread's own work (`chat_ui::side`): the reviewer is a fresh session of the chosen agent, held to the way that its card
//! says only reads (`vendors::side`), with every question it asks answered no; what it is given is the one brief of `brief`, and what comes back is ONE card under
//! the turn (`card`), which is no message of the person and never enters the agent's own session.
//!
//! Here: `offer` (what is listed, and whether a turn has anything to review: data), `menu` (the list), `slot` (what a Thread holds of its reviews and the
//! doors into them), `brief` (the one text that goes to the reviewer, made by one pure function), `gather` (what the window reads of a turn for it), `line` (the line that
//! starts the reviewer, held to reading) and `run` (one review that goes on: the reviewer's pane and what it is told).

use super::*;

mod brief;
mod gather;
mod line;
mod menu;
mod offer;
mod run;
mod slot;

pub(crate) use line::review_line;
pub(crate) use offer::{Candidate, in_order};
#[cfg(test)]
pub(crate) use run::Outcome;
#[cfg(test)]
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

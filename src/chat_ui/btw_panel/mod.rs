//! The PANEL of a side question of omp (`/btw`): a card over the right part of the Thread's pane in which one question is asked of omp, answered from the session as it stands,
//! and gone on from. It is omp's own side question (`btw`, `btw_cancel`, `get_btw_history` of its RPC) and not the card of a side (`side`, a fork of the session that another
//! program answers in): omp keeps the topics, so the panel keeps only what it needs to draw them.
//!
//! Here: `model` (what the panel shows, as data made of the log's `chat::btw::Log` and what the panel remembers, one test for each state), `card` (the card itself) and
//! `slot` (what a Thread holds of it, and the doors into it).

use super::*;

mod card;
mod model;
mod slot;

pub(in crate::chat_ui) use slot::Slot;

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod model_twins_tests;

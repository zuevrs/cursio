//! The replay fixtures used by desktop tests, without the engine's unit test modules.
pub(super) use super::*;
pub(super) use crate::menu;

include!("helpers.rs");

mod wires_guard;
mod cassette;
pub mod capture_rows;
#[cfg(feature = "gui")]
pub mod said_others;

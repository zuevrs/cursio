mod document;
#[path = "../assistant_notes_background/topic/panel.rs"]
mod file_recovery;
mod preview;
mod store;
mod ui;
use store::{Change, Error};
pub(super) use store::Index;
pub(super) use ui::{Panel, Topics};

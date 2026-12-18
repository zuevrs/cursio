//! A plugin that acts on what a person chose in a Thread: a line of the menu of selected words or of a message, and a rewrite of the draft.
//!
//! A plugin of Luau code that declares `[[message_actions]]` or `[[draft_transforms]]` in its `plugin.toml` and the permission `actions` adds lines to the menus of the Thread. A line does nothing by itself: a person
//! picks it, and only then is the plugin's function called, with the words that were chosen for it and nothing else (`material`). What it answers is words (`outcome`), which Cursio shows to the person, with where they
//! would go, before anything is done with them (`preview`); the person says yes or no, and only a yes puts the words where the manifest said (the field of this Thread, the field of a new Thread, or the clipboard), once.
//!
//! What stays Cursio's, whatever a plugin says (the people who use a Thread depend on these, so no answer can reach them):
//!
//! - The plugin is given the words that were chosen: an excerpt that a person selected in one message, one message, the draft, or what is selected in the draft. Not the messages around them, not the thoughts and calls
//!   of a turn, not the files, not the Thread, its session or its folder, and nothing before the line is picked: it listens to nothing and reads nothing by itself.
//! - Where the words go is the manifest's word, held by the host. An answer has no key for a place, a file, a program or a message to send, and nothing here sends a message to an agent: the field is the person's.
//! - What the person is shown is what is done. The words go as they were shown (the host cleaned them first, and says how many characters it left out), and the preview is the host's own card: a plugin draws none
//!   of it, and none of the card's buttons, its warnings or its words are a plugin's.
//! - An answer is bound to the Thread, the account, the words that were chosen and the selection that was made (`bind`). One that comes late, after the person has written on, switched Thread or chosen other words, is
//!   dropped whole and says so; it never overwrites a word of the draft and never sends a thing.
//! - The chips of a draft (the `@` mentions) are never given to a plugin: it is given a mark for each, and its answer must hold every mark once (`anchors`). The attachments, the citations and the pictures of the draft
//!   are not words and are never touched.
//! - A plugin that is slow, fails, answers with something that is not words, is turned off or is taken away leaves the Thread as it was, with one quiet line. With no plugin that has a line, a Thread has no more
//!   in its menus than it always had.

pub(crate) mod anchors;
pub(crate) mod bind;
pub(crate) mod material;
pub(crate) mod outcome;
pub(crate) mod preview;
pub(crate) mod within;

use std::sync::atomic::{AtomicU64, Ordering};

/// The number of the next asking of a plugin: one count for the whole window, so that an answer that comes back after the Thread that asked has gone is for nobody, and an answer is never taken by another Thread.
pub fn next_ticket() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
#[path = "plugin_action/anchors_tests.rs"]
mod anchors_tests;

#[cfg(test)]
#[path = "plugin_action/material_tests.rs"]
mod material_tests;

#[cfg(test)]
#[path = "plugin_action/outcome_tests.rs"]
mod outcome_tests;

#[cfg(test)]
#[path = "plugin_action/bind_tests.rs"]
mod bind_tests;

#[cfg(test)]
#[path = "plugin_action/preview_tests.rs"]
mod preview_tests;

#[cfg(test)]
#[path = "plugin_action/within_tests.rs"]
mod within_tests;

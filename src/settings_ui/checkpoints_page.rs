//! The part of the Agents page of the settings that is about checkpoints: the one switch, and in its words what it costs. What a checkpoint is, is `checkpoint`; what a chat
//! does with them is `acp::engine::keep`.

use super::*;
use crate::chat_checkpoint;
use crate::checkpoint::Limits;

/// The row of the switch, and what stands under it.
pub(super) const CHECKPOINTS: &str = tr_const!("Keep checkpoints");

/// What a search finds the row by besides its title: the words of the limits are here too, since the row says them.
pub(super) const CHECKPOINTS_WORDS: &str = "checkpoint checkpoints undo turn snapshot git back restore revert thread chat limits files megabytes mib size too big large";

/// What the switch's row says: what Undo gets from a checkpoint and how big a project may be before it gets none, in the words that a person has for it (files and megabytes),
/// with no word of how git keeps it. The two keys that set the limits are in the config file (`checkpoints_max_files`, `checkpoints_max_mib`), each with a comment of its own;
/// the page shows what is in force in the sentence and has no control for them.
pub(super) fn checkpoints_about(files: &str, size: &str) -> String {
    tr_f!("Lets Undo take back a whole turn; skips projects over {files} or {size}", files = files, size = size)
}

impl SettingsView {
    /// The section at the end of the Agents page: the switch (it writes `checkpoints` like the other switches do), with the limits that are in force said under it.
    pub(super) fn checkpoint_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        // The switch is one that a project may say for itself: it shows the project's own where `This project` is chosen.
        let view = self.shown();
        let on = self.switch("keep-checkpoints", view.checkpoints_in_chats(), Pick::Checkpoints, cx);
        let (files, size, _) = chat_checkpoint::limit_words(&Limits::from_config(&self.config));
        vec![self.differing(
            &view,
            crate::config::project::Key::Checkpoints,
            self.calm_says(tr!(CHECKPOINTS), Some(SharedString::from(checkpoints_about(&files, &size))), CHECKPOINTS_WORDS, on),
            cx,
        )]
    }
}

//! The part of the Agents page of the settings that is about checkpoints: the one switch, and in its words what it costs. What a checkpoint is, is `checkpoint`; what a chat
//! does with them is `acp::engine::keep`.

use super::*;

/// The row of the switch, and what stands under it.
pub(super) const CHECKPOINTS: &str = tr_const!("Keep checkpoints");

/// What a search finds the row by besides its title: the words of the limits are here too, for a person who looks for why a big project has no checkpoint.
pub(super) const CHECKPOINTS_WORDS: &str = "checkpoint checkpoints undo turn snapshot git back restore revert thread chat limits files megabytes mib size too big large";

/// What the switch's row says: what Undo goes back to and what it does without it (it reverses the edits of the turn), with no word of how git keeps a checkpoint. The two keys that
/// limit the size of a project that gets one are in the config file (`checkpoints_max_files`, `checkpoints_max_mib`), each with a comment of its own; the page has no control for them.
pub(super) const CHECKPOINTS_ABOUT: &str = tr_const!("Undo goes back to a saved copy of the folder; without one, it reverses the turn's edits");

impl SettingsView {
    /// The section at the end of the Agents page: the switch (it writes `checkpoints` like the other switches do), with what Undo does with it and without it said under it.
    pub(super) fn checkpoint_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        // The switch is one that a project may say for itself: it shows the project's own where `This project` is chosen.
        let view = self.shown();
        let on = self.switch("keep-checkpoints", view.checkpoints_in_chats(), Pick::Checkpoints, cx);
        vec![self.differing(
            &view,
            crate::config::project::Key::Checkpoints,
            self.calm_row(calm::Row::new(tr!(CHECKPOINTS)).hint(tr!(CHECKPOINTS_ABOUT)).words(CHECKPOINTS_WORDS), on),
            cx,
        )]
    }
}

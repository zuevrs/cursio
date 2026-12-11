//! The part of the Agents page of the settings that is about checkpoints: the switch, what it costs, and the two limits as the
//! values that are in force. What a checkpoint is, is `checkpoint`; what a chat does with them is `acp::engine::keep`.

use super::*;
use crate::chat_checkpoint;
use crate::checkpoint::Limits;
use crate::design::{Form, Shaped};

/// What the switch's row says: what Undo gets from a checkpoint and what it costs, with no word of how git keeps it (P3-9 of the third
/// audit). What a checkpoint is made of is in the config file's own comment over `checkpoints`.
pub(super) const CHECKPOINTS_ABOUT: &str = tr_const!("Undo can take back a whole turn. It uses disk space in big projects.");
/// The two rows of the section: the switch, and the limits that are in force (set in the file, so the row shows them and has no control).
pub(super) const CHECKPOINTS: &str = tr_const!("Keep checkpoints");
pub(super) const CHECKPOINT_LIMITS: &str = tr_const!("Checkpoint limits");

/// What the row of the limits says, in the words that a person has for them: how big a project may be, and what is left out. The two
/// keys that set them are in the config file (`checkpoints_max_files`, `checkpoints_max_mib`), each with a comment of its own.
pub(super) fn limits_words(files: &str, size: &str, one: &str) -> String {
    tr_f!("A project over {files} or {size} gets none; a file over {one} is left out.", files = files, size = size, one = one)
}

impl SettingsView {
    /// The section at the end of the Agents page: the switch (it writes `checkpoints` like the other switches do), and a row that says
    /// what the limits are, which are set in the file (`checkpoints_max_files`, `checkpoints_max_mib`) and are no controls here.
    pub(super) fn checkpoint_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        // The switch is one that a project may say for itself: it shows the project's own where `This project` is chosen.
        let view = self.shown();
        let on = self.switch("keep-checkpoints", view.checkpoints_in_chats(), Pick::Checkpoints, cx);
        let limits = Limits::from_config(&self.config);
        let (files, size, one) = chat_checkpoint::limit_words(&limits);
        let value = |name: &'static str, text: String| {
            named(
                div()
                    .flex_none()
                    .h(px(22.0))
                    .px(px(controls::SM))
                    .flex()
                    .items_center()
                    .shaped(Form::Chip)
                    .tone(&theme, Tone::Sunken)
                    .text_size(px(11.5))
                    .text_color(theme.text)
                    .child(SharedString::from(text)),
                move || name.to_string(),
            )
        };
        let said = SharedString::from(limits_words(&files, &size, &one));
        let shown = div().flex().items_center().gap(px(controls::SM)).child(value("checkpoints-max-files", files)).child(value("checkpoints-max-size", size));
        vec![
            self.differing(
                &view,
                crate::config::project::Key::Checkpoints,
                self.calm_row(calm::Row::new(tr!(CHECKPOINTS)).hint(tr!(CHECKPOINTS_ABOUT)).words("checkpoint checkpoints undo turn snapshot git back restore revert thread chat"), on),
                cx,
            ),
            self.calm_says(tr!(CHECKPOINT_LIMITS), Some(said), "checkpoint limits files megabytes mib size too big large", shown),
        ]
    }
}

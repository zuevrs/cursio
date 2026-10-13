//! The part of the Agents page of the settings that is about checkpoints: the switch, what it costs, and the two limits as the
//! values that are in force. What a checkpoint is, is `checkpoint`; what a chat does with them is `acp::engine::keep`.

use super::*;
use crate::chat_checkpoint;
use crate::checkpoint::Limits;

impl SettingsView {
    /// The section at the end of the Agents page: the switch (it writes `checkpoints` like the other switches do), and a row that says
    /// what the limits are, which are set in the file (`checkpoints_max_files`, `checkpoints_max_mib`) and are no controls here.
    pub(super) fn checkpoint_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let on = self.switch("keep-checkpoints", self.config.checkpoints, Pick::Checkpoints, cx);
        let limits = Limits::from_config(&self.config);
        let (files, size, one) = chat_checkpoint::limit_words(&limits);
        let value = |name: &'static str, text: String| {
            named(
                div()
                    .flex_none()
                    .h(px(22.0))
                    .px(px(9.0))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .bg(theme.chip)
                    .text_size(px(11.5))
                    .text_color(theme.text)
                    .child(SharedString::from(text)),
                move || name.to_string(),
            )
        };
        let shown = div().flex().items_center().gap(px(6.0)).child(value("checkpoints-max-files", files)).child(value("checkpoints-max-size", size));
        let said = SharedString::from(format!(
            "A project with more files, or more megabytes, than these gets no checkpoints, and a file over {one} is left out. They are set \
             in the config file, as checkpoints_max_files and checkpoints_max_mib"
        ));
        vec![
            Item::Heading("Checkpoints"),
            self.row(
                "Keep a checkpoint at each turn",
                "A chat keeps the files of its project when a turn begins and when it ends, so that the turn can be taken back from the chat with Undo. Each one reads the whole project while the agent waits, and writes into the project's own .git (objects and refs: your files, your index and your branches are not touched)",
                "checkpoint checkpoints undo turn snapshot git back restore revert chat",
                on,
            ),
            self.row_told("Checkpoint limits", Some((said, theme.text_dim)), "checkpoint limits files megabytes mib size too big large", shown),
        ]
    }
}

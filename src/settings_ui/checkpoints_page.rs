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
        let on = self.switch("keep-checkpoints", self.config.checkpoints_in_chats(), Pick::Checkpoints, cx);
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
                    .rounded_full()
                    .tone(&theme, Tone::Sunken)
                    .text_size(px(11.5))
                    .text_color(theme.text)
                    .child(SharedString::from(text)),
                move || name.to_string(),
            )
        };
        let shown = div().flex().items_center().gap(px(controls::SM)).child(value("checkpoints-max-files", files)).child(value("checkpoints-max-size", size));
        let said = SharedString::from(format!(
            "Over these, a project gets no checkpoints; a file over {one} is left out. Set in the config file: checkpoints_max_files and \
             checkpoints_max_mib"
        ));
        vec![
            Item::Heading("Checkpoints"),
            self.row(
                "Keep a checkpoint at each turn",
                "Lets Undo take a turn back. It reads the whole project at the start and end of each turn, and writes only objects and refs into the project's .git (or Cursio's own store when the folder is not in git). On for threads unless you turn it off",
                "checkpoint checkpoints undo turn snapshot git back restore revert thread chat",
                on,
            ),
            self.row_told("Checkpoint limits", Some((said, theme.text_dim)), "checkpoint limits files megabytes mib size too big large", shown),
        ]
    }
}

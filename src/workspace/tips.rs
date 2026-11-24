//! The line of tips under the field of the empty Thread, on the window's side (`chat_ui::tips`, b3395): the cross on it writes the setting `show_tips` off, as the switch `Show tips in a new
//! Thread` of the settings does, and every Thread that is open is told what the config says now, so that none of them draws the line.

use super::*;
use crate::config_edit::{self, Pick};

impl Workspace {
    /// The cross of the line was pressed in one Thread: the setting is written off, the config this window holds says it too, and the Threads are told. A file that cannot be written is
    /// said and the Threads that are open stop showing the line all the same: a person who sent it away does not see it come back until the window starts again.
    pub(super) fn tips_dismissed(&mut self, cx: &mut Context<Self>) {
        if let Err(problem) = config_edit::save(&Pick::ShowTips(false).changes()) {
            eprintln!("cursio: {problem}");
        }
        self.config.show_tips = false;
        self.tips_told(false, cx);
    }

    /// Every Thread that is open is told whether it shows the line of tips: what the settings say now (`on`).
    pub(super) fn tips_told(&mut self, on: bool, cx: &mut Context<Self>) {
        for pane in self.panes.values() {
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| chat.set_show_tips(on, cx));
            }
        }
    }
}

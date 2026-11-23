//! The models that the person left out of an agent's list of models, on the window's side (`chat_ui::model_hidden`, `[model_hidden]`): the Settings write the config, and every Thread
//! that is open is told what the config says now, so that its lists leave out the same models the next time they open. Nothing is asked of an agent and no file is written here.

use super::*;

impl Workspace {
    /// Every Thread that is open is told the models that this window holds as left out of the lists.
    pub(super) fn model_hidden_pushed(&mut self, cx: &mut Context<Self>) {
        let hidden = self.config.model_hidden.clone();
        for pane in self.panes.values() {
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| {
                    chat.set_model_hidden(&hidden);
                    cx.notify();
                });
            }
        }
    }
}

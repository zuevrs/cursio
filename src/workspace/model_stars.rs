//! The stars of a Thread's list of models, on the window's side (`chat_ui::model_stars`, `build138_thread_send_models` t2): a press in one Thread
//! is written to the config under `[model_stars]`, and every Thread that is open is told what the config says now, so that the same agent's list in
//! another Thread has the same stars the next time it opens.

use super::*;
use crate::config_edit::{self, Pick};

impl Workspace {
    /// A star was pressed: `values` are ALL the models starred for the agent whose card's key is `agent` now, the order they were starred in. The
    /// config file is written (an agent with none has no key), the config this window holds says it too, and the Threads are told.
    pub(super) fn model_stars_changed(&mut self, agent: &'static str, values: Vec<String>, cx: &mut Context<Self>) {
        if let Err(problem) = config_edit::save(&Pick::ModelStars(agent, values.clone()).changes()) {
            eprintln!("cursio: {problem}");
        }
        self.model_stars_told(agent, values, cx);
    }

    /// What the window holds of the stars is made to say `values` for `agent`, and every Thread that is open is told. No file is written here.
    pub(super) fn model_stars_told(&mut self, agent: &'static str, values: Vec<String>, cx: &mut Context<Self>) {
        if values.is_empty() {
            self.config.model_stars.remove(agent);
        } else {
            self.config.model_stars.insert(agent.to_string(), values);
        }
        self.model_stars_pushed(cx);
    }

    /// Every Thread that is open is told the stars that this window holds.
    pub(super) fn model_stars_pushed(&mut self, cx: &mut Context<Self>) {
        let stars = self.config.model_stars.clone();
        for pane in self.panes.values() {
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, _| chat.set_model_stars(&stars));
            }
        }
    }
}

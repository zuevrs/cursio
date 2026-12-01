//! What a new Thread of each agent starts with, on the window's side (`chat_ui::model_menu::next_foot`, `[agent_start.KEY]`): a level chosen in the foot of another agent's tab of the first menu is
//! written to the config as the word that agent's next Thread starts with, the config this window holds says it too (the next start reads it from there), and every Thread that is open is told, so
//! that its menu shows the choice when the tab is lit again. Nothing is asked of any agent here and no file of an agent's is touched.

use super::*;
use crate::config::StartWord;
use crate::config_edit::{self, Pick};

impl Workspace {
    /// A level was chosen in the foot of another agent's tab: the config file is written (`agent` is the key of a card), the config this window holds says it, and the Threads are told.
    pub(super) fn start_word_changed(&mut self, agent: &'static str, word: StartWord, value: Option<String>, cx: &mut Context<Self>) {
        if let Err(problem) = config_edit::save(&Pick::AgentStart(agent, word, value.clone()).changes()) {
            eprintln!("cursio: {problem}");
        }
        self.start_word_told(agent, word, value, cx);
    }

    /// What the window holds of the start words is made to say `value` for `word` of `agent`, and every Thread that is open is told. No file is written here.
    pub(super) fn start_word_told(&mut self, agent: &'static str, word: StartWord, value: Option<String>, cx: &mut Context<Self>) {
        let table = self.config.agent_start.entry(agent.to_string()).or_default();
        match word {
            StartWord::Model => table.model = value,
            StartWord::Effort => table.effort = value,
            StartWord::Mode => table.mode = value,
            // The level of Cursio's tools is no word of a start line, and no foot of a tab offers it.
            StartWord::Tools => {}
        }
        if table.is_empty() {
            self.config.agent_start.remove(agent);
        }
        self.start_words_pushed(cx);
    }

    /// Every Thread that is open is told the start words that this window holds.
    pub(super) fn start_words_pushed(&mut self, cx: &mut Context<Self>) {
        let starts = self.config.agent_start.clone();
        for pane in self.panes.values() {
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| {
                    chat.set_agent_starts(&starts);
                    cx.notify();
                });
            }
        }
    }
}

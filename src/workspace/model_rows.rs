//! The line under a Thread's row, the agent and the model it runs on (`list_rows = "with_model"`, `build138_thread_send_models` t3, research31c I08).
//!
//! The words are `model_line`'s; this says which Thread speaks for a row of the vertical tabs, what an earlier session of the Sessions panel is told by, how
//! much room the line takes, and what the palette command writes. With the choice at its default (`title`) every function here answers with nothing and no
//! room before it reads a pane, so the lists are drawn as they were.

use super::*;
use crate::model_line;
use crate::sidebar::{self as model, Row};

impl Workspace {
    /// The words under the title of a tab's row: the agent's word and the model of the Thread that speaks for the tab, `Claude Code, Sonnet 5.5`. None for the
    /// default choice, for a tab that holds no Thread (a Terminal is not given a line), while the list is the eye's (its rows have their state line), for a
    /// tab that lists its busy panes (the lines are under it) and for a tab whose row already says something under the name (the facts a person asked for:
    /// a row is never three lines). A Thread that has not yet said its agent or its model says what it has, and the line grows as it learns more.
    pub(super) fn side_model_line(&self, row: &Row, cx: &gpui_kit::App) -> Option<String> {
        if !self.config.list_rows.shows_model() || self.sidebar.activity || !model::each_of(row).is_empty() {
            return None;
        }
        let room = super::tab_facts::room_for(self.sidebar.width.map_or(model::WIDTH, model::clamp_width));
        if !crate::facts::line(&row.facts, self.config.list_facts(), room).is_empty() {
            return None;
        }
        let tab = self.tabs.get(row.place).filter(|tab| tab.id == row.tab)?;
        // The Thread that speaks for the tab is the pane that has the keyboard when that is one, and else the first of the others in the order they stand.
        let leaves = self.float.panes(tab);
        let thread = std::iter::once(tab.focused)
            .chain(leaves.iter().copied())
            .find(|id| self.panes.get(id).is_some_and(|pane| pane.terminal.read(cx).chat().is_some()))?;
        let terminal = self.panes.get(&thread)?.terminal.read(cx);
        let log = terminal.chat()?;
        let footer = crate::chat_options::footer(&log.who, &log.settings);
        model_line::line(&log.who, model_line::live_model(&footer).as_deref())
    }

    /// How much taller than one line a row of the Sessions panel's earlier sessions is: the room of the line, for every row, with the choice on, and none
    /// otherwise. It does not depend on what the file of the session said, so that the list's count of rows and the rows themselves cannot disagree.
    pub(in crate::workspace) fn session_model_room(&self) -> f32 {
        if self.config.list_rows.shows_model() { model_line::session_room() } else { 0.0 }
    }

    /// The line under the title of an earlier session: its agent and the model its file says used most (`model_line::used_model`), the agent alone for a
    /// session whose file was not read or an agent that keeps none. None for the default choice.
    pub(in crate::workspace) fn session_model_words(&self, agent: &str, digest: Option<&crate::sessions::Digest>) -> Option<String> {
        if !self.config.list_rows.shows_model() {
            return None;
        }
        model_line::line(agent, digest.and_then(|digest| model_line::used_model(&digest.models)).as_deref())
    }

    /// The palette command: the other of the two choices, saved like the switch of Settings, Appearance.
    pub(super) fn toggle_list_model(&mut self, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::ListRows(crate::config::ListRows::from_switch(!self.config.list_rows.shows_model()))));
    }
}

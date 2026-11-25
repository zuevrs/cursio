//! The line under a Thread's row, the agent and the model it runs on (`list_rows = "with_model"`, `build138_thread_send_models` t3, research31c I08).
//!
//! The words are `model_line`'s; this says which Thread speaks for a row of the vertical tabs, what an earlier session of the list's group `Earlier` is told by, how
//! much room the line takes, and what the palette command writes. With the choice at its default (`title`) every function here answers with nothing and no
//! room before it reads a pane, so the lists are drawn as they were.
//!
//! The line is under a Thread wherever the list names one (b885): a tab's row, an earlier session of the list's group `Earlier` (`session_model_words`; the rows at work of the
//! panel at the left, which had one too, are gone with the panel, his A1089a), and a tab of another computer, which that computer's window tells
//! (`tab_model_line`, `Workspace::far_tabs`). A row that already says something of its own under its name keeps it: the eye's state line, the facts
//! a person asked for, the lines of the busy panes, the fold line of a manager's family.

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
        let room = super::tab_facts::room_for(self.list_chosen().map_or(model::WIDTH, model::clamp_width));
        if !crate::facts::line(&row.facts, self.config.list_facts(), room).is_empty() {
            return None;
        }
        self.tab_model_line(row.place, row.tab, cx)
    }

    /// What the Thread that speaks for the tab at `place` says of its agent and model (`id` is the tab's own number: a place that moved since is no
    /// answer), whatever the list does with it: the row of this window's own list draws it when nothing else stands under its name (`side_model_line`),
    /// and the row that another window's list draws for this tab carries it (`far_tabs`, `Row::model`). None for the default choice and for a tab that
    /// holds no Thread. The Thread that speaks is the pane that has the keyboard when that is one, and else the first of the others in the order they stand.
    pub(super) fn tab_model_line(&self, place: usize, id: u64, cx: &gpui_kit::App) -> Option<String> {
        if !self.config.list_rows.shows_model() {
            return None;
        }
        let tab = self.tabs.get(place).filter(|tab| tab.id == id)?;
        let leaves = self.float.panes(tab);
        let thread = std::iter::once(tab.focused)
            .chain(leaves.iter().copied())
            .find(|id| self.panes.get(id).is_some_and(|pane| pane.terminal.read(cx).chat().is_some()))?;
        self.pane_model_line(thread, cx)
    }

    /// The same words for one pane: its Thread's agent and model, none for a pane that is a Terminal and for the default choice.
    fn pane_model_line(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<String> {
        if !self.config.list_rows.shows_model() {
            return None;
        }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let log = terminal.chat()?;
        let footer = crate::chat_options::footer(&log.who, &log.settings);
        // A model that is the person's own is a mask while the window hides what is private (`hide_private`).
        let model = model_line::live_model(&footer).map(|chip| match footer.model.as_ref() {
            Some(control) => crate::privacy::chip_words(self.config.hide_private, control, chip),
            None => chip,
        });
        model_line::line(&log.who, model.as_deref())
    }

    /// The line under the title of an earlier session: its agent and the model its file says used most (`model_line::used_model`), the agent alone for a
    /// session whose file was not read or an agent that keeps none. None for the default choice.
    pub(in crate::workspace) fn session_model_words(&self, agent: &str, digest: Option<&crate::sessions::Digest>) -> Option<String> {
        if !self.config.list_rows.shows_model() {
            return None;
        }
        // The model the file says, as the person's own is said while the window hides what is private (`hide_private`): the name stands for its id, which the line has not kept.
        let model = digest.and_then(|digest| model_line::used_model(&digest.models)).map(|name| crate::privacy::model_words(self.config.hide_private, &name, &name).into_owned());
        model_line::line(agent, model.as_deref())
    }

    /// The palette command: the other of the two choices, saved like the switch of Settings, Appearance.
    pub(super) fn toggle_list_model(&mut self, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::ListRows(crate::config::ListRows::from_switch(!self.config.list_rows.shows_model()))));
    }
}

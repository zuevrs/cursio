//! The foot under the tab of ANOTHER agent in the first menu (the owner's A1196: the model menu of any ready agent shows, under its models, what a Thread of that agent would show).
//!
//! The Thread's own foot is made from the settings that its agent says now (`chat_options::footer_in`, `model_menu::rows`, the block of `effort_card`). The foot of another tab is made by the SAME
//! functions from the settings that the agent said the last time (`small_jobs::levels_of`: what a read of its models heard in the answer of `session/new`, or what a Thread of it said), so
//! there is one plan with two sources and no second way of drawing it. Only the levels of effort are in it: that is the one thing of the foot that a word of a start carries to the next Thread
//! (`[agent_start.KEY] effort`, which `profiles::line_with_starts` puts on the line of that Thread). The size of the window, Fast mode, the mode and the door to the agent's own settings belong
//! to a Thread that is open and are not offered here; where nothing is known of the agent's levels there is no foot, and the tab says so in one line (nothing is made up).
//!
//! A level chosen here is for the NEXT Thread of that agent: it is told to the window as `ChatEvent::StartWith`, which writes the word and tells the Threads, and the menu shows it as chosen
//! when the tab is lit again. The Thread that is open is never asked anything.

use super::*;
use crate::config::{AgentStart, StartWord};
use std::collections::BTreeMap;

/// What stands under the tab of another agent.
pub(in crate::chat_ui) struct NextFoot {
    /// The agent's control as its next Thread would start: its levels, with the one that the start word names lit. A blank control where nothing is known, which has nothing to draw.
    pub(in crate::chat_ui) control: chat_options::ModelControl,
    /// A quiet line stands under the tab's models in place of a foot: nothing is known of the agent's levels (no Thread of it and no read that opened a session has said them), or it said none the last time, or its card
    /// says why it has no Effort row at all (`MenuNotes::no_effort`). A tab that has models says that reason, or that it offered none, or that its settings appear when a Thread opens (a tab with none says its own sentence alone).
    pub(in crate::chat_ui) unknown: bool,
}

/// A control with nothing in it: the foot of a tab that has nothing to show.
fn blank() -> chat_options::ModelControl {
    chat_options::ModelControl {
        id: String::new(),
        chip: String::new(),
        level: None,
        mark: String::new(),
        searchable: false,
        rows: Vec::new(),
        levels_id: None,
        levels_title: String::new(),
        levels: Vec::new(),
        levels_note: None,
        fast: None,
        context: None,
        forced: None,
        ran: None,
        recommended: Vec::new(),
        efforts: Vec::new(),
    }
}

impl ChatView {
    /// The foot of the tab of the agent with this card's `key` and `name`, from what that agent said of its levels the last time (`small_jobs::levels_of`) and what the person said that its next Thread
    /// starts with (`starts`). An agent that was never heard has no foot and `unknown`; one that was heard and has no levels has no foot and `unknown` too, for a tab that shows models and no row of levels
    /// and says nothing of why leaves a person to wonder whether something hid it.
    pub(in crate::chat_ui) fn next_foot(&self, key: &str, name: &str, cx: &App) -> NextFoot {
        let mut foot = self.heard_foot(key, name, cx);
        // An agent whose card says why it has no Effort row has that reason under its tab whatever it said of its levels: there is nothing to draw, and the line is what the tab says in its place.
        let says_why = crate::vendors::by_key(key).is_some_and(|vendor| vendor.spec().menu_notes().no_effort.is_some());
        if says_why && foot.control.levels.is_empty() && foot.control.forced.is_none() {
            foot.unknown = true;
        }
        foot
    }

    /// `next_foot` as the agent's own words make it, before its card's reason for a missing row is put in.
    fn heard_foot(&self, key: &str, name: &str, cx: &App) -> NextFoot {
        // An agent that was never heard and one that was heard with no levels both have the quiet line (`ModelMenu::foot_words` says which of the two it is).
        let Some(mut levels) = crate::small_jobs::levels_of(key).flatten() else { return NextFoot { control: blank(), unknown: true } };
        // The word that the next Thread starts with is the level that is on, where the agent lists it: a word that it does not list (it said other levels since) is no level of its, and what it last had is shown.
        if let Some(word) = self.starts.get(key).and_then(|start| start.effort.as_deref()).filter(|word| levels.choices.iter().any(|choice| choice.value == *word)) {
            levels.current = word.to_string();
        }
        // Where the agent's own settings force the level in the folder that the next Thread works in, the foot says that in its one quiet line and has no slider, as the Thread's own does.
        let here = self.agent_is_here();
        let folder = self.terminal.read(cx).chat().and_then(|log| log.folder_text_here(here));
        let control = chat_options::footer_in(name, std::slice::from_ref(&levels), folder.as_deref()).model;
        match control {
            Some(control) if !control.levels.is_empty() || control.forced.is_some() => NextFoot { control, unknown: false },
            _ => NextFoot { control: blank(), unknown: false },
        }
    }

    /// What stands under the tab of every OTHER agent of the first menu, for the plan of the menu (`newroom::menus::first_tabbed`, which counts one foot at a time) to be as tall as the tallest tab: the
    /// control of each foot, and 1 where the foot is the one quiet line that says its levels are not known (counted as a row, a little more than it is), else 0. The star, the `+` and an agent that is no
    /// card have no foot. Which agents they are is what the button of the chip found when it asked the list of agents (`placing.others`): the draw of the Thread cannot ask that list itself, as it
    /// reads this very Thread, so the first frame plans for the Thread's own tab alone and the next one for them all.
    pub(in crate::chat_ui) fn other_feet(&self, cx: &App) -> Vec<(chat_options::ModelControl, usize)> {
        let others = self.placing.others.borrow().clone();
        others
            .iter()
            .map(|(key, name)| {
                let foot = self.next_foot(key, name, cx);
                (foot.control, usize::from(foot.unknown))
            })
            .collect()
    }

    /// A level was chosen in the foot of the tab of the agent with this card's `agent` key: it is the word that the next Thread of that agent starts with. The window writes it to the config and tells
    /// the Threads (`ChatEvent::StartWith`); what this Thread holds is made to say it at once, so that the choice is seen as soon as it is made. The Thread that is open is not asked anything.
    pub(in crate::chat_ui) fn start_effort(&mut self, agent: &'static str, value: String, cx: &mut Context<Self>) {
        self.starts.entry(agent.to_string()).or_default().effort = Some(value.clone());
        cx.emit(ChatEvent::StartWith { agent, word: StartWord::Effort, value: Some(value) });
        cx.notify();
    }

    /// What the config says a new Thread of each agent starts with, as the window gives it when the file changed (`Workspace::start_words_pushed`).
    pub fn set_agent_starts(&mut self, starts: &BTreeMap<String, AgentStart>) {
        self.starts = starts.clone();
    }
}

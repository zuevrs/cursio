//! The tab row of the first menu (`design50b_model_menu_agent_tabs`, the owner's A833: "и выбор агента и модели удобнее"): ONE menu chooses the agent and the model.
//! A star tab and then one tab for each agent that is READY (the agents that the `+` menu and the first screen call ready: here, not asked to sign in, not
//! failed), the agent the Thread is with first and lit; under the row a field that searches the lit tab's models, and under the field the models of the lit tab.
//!
//! This file is the plan as plain data, so that every agent of `chat_options::fixtures` is tested without a window: which tabs there are (`tabs`), what the
//! lit tab lists for a query (`entries`), which rows the first menu keeps under the tab row (`rows_for`) and whether a model goes along with a switch of the
//! agent (`carries`). `model_menu::tabs_view` draws it.
//!
//! What the window knows of ANOTHER agent's models is what a Thread of that agent listed, in this run or in an earlier one, or what a read of the agent gave with no Thread at all
//! (`small_jobs::listed`, `models_probe`: the last list is kept on disk, and a list that is from an earlier run says when it was seen); no card carries a list. Lighting the tab of
//! an agent that has none asks for the read (`model_menu::tabs_view`), and while it goes on the tab says `Reading the models` with the row that goes on with the agent still under
//! it. A tab of an agent that told nothing and whose read gave none has no list to show and no list is made up: it has a quiet line that says why and what to do (`Entry::NoList`) over
//! the one row `Continue with Codex`, and no field, there being nothing to search (`shows_field`; the owner's A986f: a field over one row read as models that did not load). The last tab
//! is a `+`: the agents that wait for a sign-in, the Terminal and `Add an agent`, which are not tabs (the owner's A871: the row `All agents` said the tab row again and was the one door to them).
//! Where the row has no room for a tab of every ready agent (`Tabs::fitted`: a tab is never narrower than its mark with a point of air at each side) the tail of the window's list has no tab and is
//! the first rows of the `+` (`More::ready`, three dots where there are some), and a press on one lights that agent, whose tab takes a place in the row and the tail of the others goes to the `+` (the owner's A1163f: with many agents ready the strip ran out of the card). The lit agent's tab says its name beside its mark (`Tabs::strip`), measured and never cut.

use super::agent_list::{AgentList, AgentRow};
use super::model_menu::{self, Part};
use super::{model_search, model_stars};
use crate::chat_options::{ModelControl, ModelRow};
use model_search::Line;
use std::time::{Duration, Instant};

/// What the one row of a tab of an agent that has told no models says (`Continue with Codex`), in the language of the window with the agent's name where the translation puts it. It is the
/// row of the translation that the limit line's button of the same name has (`chat_states::Action::ContinueWith`): a name put after a bare English `Continue with` stayed English in every language.
pub(super) fn continue_words(agent: &str) -> String {
    tr_f!("Continue with {agent}", agent = agent)
}
/// What the star tab says while nothing is starred in the lists that are known.
pub(super) const NO_STARS: &str = tr_const!("Star a model to keep it here");
/// What the lit tab says where its agent has no model to choose.
pub(super) const NO_MODELS: &str = tr_const!("No model to choose");

/// How many rows of the lit tab's list the menu shows before the list scrolls: the rows under the field, which are as many as a hand can reach without the list
/// taking more than half of a pane that is not tall.
pub(super) const LIST_ROWS: usize = 7;
/// The fewest rows the list under the field is tall in, whatever the agent lists.
pub(super) const LEAST_ROWS: usize = 3;
/// How many rows tall the list of a lit tab grows at the most where its agent lists more than the Thread's own agent does: as many as it lists, and fewer where the window has no room for them
/// over the chip (`ChatView::menu_fit`, which gives rows up before the menu gives up its place). The room is what limits it in a window of a usual size; this is the stop for a very tall one, where
/// a list of dozens of models would be a wall (past it the list scrolls, as every list of the menu does).
pub(super) const GROW_ROWS: usize = 16;
/// How tall a tab is: a mark of a compact size with room for the pointer. `model_menu::tabs_view` draws the row with it and `newroom::menus::first_tabbed` counts it.
pub(super) const TAB_BOX: f32 = 32.0;
/// The mark that an agent's tab is drawn with (`model_menu::tabs_view`).
pub(super) const TAB_MARK: f32 = 16.0;
/// The gap between two tabs of the row.
pub(super) const TAB_GAP: f32 = 2.0;
/// The narrowest a tab is made where many agents are ready: its mark with a point of air at each side, so that the mark stays whole. A row never has more tabs than it holds at this width
/// (`tabs_that_fit`): the agents that do not fit have no tab (`Tabs::fitted`).
pub(super) const LEAST_TAB: f32 = TAB_MARK + 2.0;
/// The size that the name on the lit agent's tab is set at, in design points.
pub(super) const TAB_LABEL: f32 = 12.5;
/// The room before the mark of the lit agent's tab, the gap between its mark and its name, and the room after the name.
pub(super) const LIT_BEFORE: f32 = 8.0;
pub(super) const LIT_GAP: f32 = 6.0;
pub(super) const LIT_AFTER: f32 = 10.0;
/// What a measured name is made wider by, so that a name that the layout sets a hair wider than the measure did (a font that rounds its advances another way) is still whole and not cut at its end.
pub(super) const LIT_SAFETY: f32 = 2.0;

/// How wide the lit agent's tab is where it says its name: the mark, the gap, the name as it was measured (`name`, in design points) and the room round them. It is the width that the tab is
/// given before any other tab is, and it is never cut to make room: a name that is whole is what the tab is for (a name set in a fixed width once ran out of its highlight in a narrow menu).
pub(super) fn lit_width(name: f32) -> f32 {
    LIT_BEFORE + TAB_MARK + LIT_GAP + name.max(0.0) + LIT_SAFETY + LIT_AFTER
}
/// How tall a row of the list is with the gap that follows it (a row is `MENU_ROW`, and the gap of the list is 2).
pub(super) const ROW_PITCH: f32 = crate::controls::MENU_ROW + 2.0;
/// What the field's row takes of the head: its own height and the air over it and under it, with the hairline at its foot.
pub(super) const WELL: f32 = model_search::FIELD + 2.0 * super::S1;

/// How wide each of `count` tabs is drawn in a row `room` points wide: what the room has left after the gaps, shared by all of them, as wide as a tab is tall at most (`TAB_BOX`) and never
/// narrower than `LEAST_TAB`. A row that has more tabs than `tabs_that_fit` says is wider than its room, and `Tabs::fitted` is what keeps the row to it.
pub(super) fn tab_width(room: f32, count: usize) -> f32 {
    let count = count.max(1) as f32;
    ((room - TAB_GAP * (count - 1.0)) / count).clamp(LEAST_TAB, TAB_BOX)
}

/// The most AGENTS' tabs a row holds: Cursor's picker holds nine and puts the rest behind its one door, and a row of more is a strip of marks too small to tell apart (with fifteen agents ready they
/// were 17 points wide). The star and the `+` are no agents and take no place of the nine (`FRAME_TABS`): counted among them, eight agents ready were seven tabs and one row under the `+`, in a
/// card that has the width for ten tabs. The agents that have no tab are the first rows of the `+` (`More::ready`).
pub(super) const MOST_TABS: usize = 9;
/// The tabs of the row that are no agent's: the star at its head and the `+` at its end.
pub(super) const FRAME_TABS: usize = 2;

/// How many tabs a row `room` points wide holds, every one of them at its narrowest (`LEAST_TAB`) with a gap between each two, and never more than `MOST_TABS` agents' with the star and the `+`.
fn tabs_that_fit(room: f32) -> usize {
    (((room + TAB_GAP) / (LEAST_TAB + TAB_GAP)).floor().max(0.0) as usize).min(MOST_TABS + FRAME_TABS)
}

/// An agent of the row of tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Who {
    /// What the catalogue and the config know it by (`claude-code`); empty for the agent in use that is no row of the catalogue.
    pub(super) id: String,
    pub(super) name: String,
    /// The key of its card, where it is one: what its stars and its seen models are kept under. An agent that is no card has no key, and so no list and no star.
    pub(super) key: Option<&'static str>,
    /// The Thread is with it now.
    pub(super) own: bool,
    /// The line that starts it, as the window's list of agents has it (empty where there is none): a read of its models over a connection of its own starts it as a Thread does.
    pub(super) command: String,
}

impl Who {
    fn of(row: &AgentRow, own: bool) -> Who {
        Who { id: row.id.clone(), name: row.name.clone(), key: crate::vendors::by_name(&row.name).map(|vendor| vendor.spec().key), own, command: row.command.clone() }
    }

    /// What a script knows the agent's tab by: `chat-model-tab-{slug}`.
    pub(super) fn slug(&self) -> String {
        crate::probe::slug(&self.name, || "agent".to_string())
    }
}

/// One tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    /// The models that were starred, of every agent whose list is known.
    Star,
    Agent(Who),
    /// The `+` at the end of the row: what the tabs have no place for (`More`).
    More,
}

/// What the `+` tab lists, from the window's list of agents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct More {
    /// The agents that are ready and have no tab because the row has no room for one (`Tabs::strip`): the tail of the window's list, in its order. They are the first rows of the `+`, and a
    /// press on one lights the agent, as a press on its tab would (`Door::Ready`).
    pub(super) ready: Vec<Who>,
    /// The agents that are here and have no tab because they are not ready: each with the quiet word that says why (`Sign in`, `Failed`).
    pub(super) waiting: Vec<(Who, String)>,
    /// The Thread has said nothing: the Terminal is a choice too (`AgentList::terminal`).
    pub(super) terminal: bool,
    /// What a choice carries, said once at the foot where something was said in the Thread (`agent_list::foot_words`).
    pub(super) carries: Option<String>,
}

/// The row of tabs: the star first, then the agent the Thread is with, then the other agents that are ready, in the order of the window's own list of agents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tabs {
    pub(super) items: Vec<Tab>,
    /// Which tab is the Thread's own agent: the one that is lit when the menu opens.
    pub(super) own: usize,
    /// What the last tab, the `+`, lists.
    pub(super) more: More,
}

/// The agents of the tabs other than the Thread's own that are a card of the vendors, as the key of the card and the name: the ones whose tab has a foot of its own (`model_menu::next_foot`).
pub(super) fn others_of(tabs: &Tabs) -> Vec<(&'static str, String)> {
    tabs.items
        .iter()
        .filter_map(|tab| match tab {
            Tab::Agent(who) if !who.own => who.key.map(|key| (key, who.name.clone())),
            _ => None,
        })
        .collect()
}

/// The tabs of a Thread's first menu, from the list of agents the window gives (`agent_list`). None where fewer than two agents are ready: a menu with nobody to
/// switch to has no tab row and is the menu it was. A ready agent is one the list has with no word at its right (`Sign in`, `Failed`); the agent in use is
/// one whatever its word, because the Thread is with it. An agent that waits for a sign-in has no tab and is a row of the `+` tab, with the Terminal and `Add an agent`.
pub(super) fn tabs(list: &AgentList) -> Option<Tabs> {
    let ready: Vec<&AgentRow> = list.rows.iter().filter(|row| row.in_use || row.word.is_empty()).collect();
    let mut agents: Vec<Who> = Vec::new();
    match ready.iter().find(|row| row.in_use) {
        Some(row) => agents.push(Who::of(row, true)),
        // The agent of the Thread is none of the list's rows (a program a person's own config names): it is still the one the Thread is with.
        None if !list.current.is_empty() => {
            agents.push(Who {
                id: String::new(),
                name: list.current.clone(),
                key: crate::vendors::by_name(&list.current).map(|vendor| vendor.spec().key),
                own: true,
                command: String::new(),
            })
        }
        None => return None,
    }
    agents.extend(ready.iter().filter(|row| !row.in_use).map(|row| Who::of(row, false)));
    if agents.len() < 2 {
        return None;
    }
    let mut items = vec![Tab::Star];
    items.extend(agents.into_iter().map(Tab::Agent));
    items.push(Tab::More);
    let waiting = list.rows.iter().filter(|row| !(row.in_use || row.word.is_empty())).map(|row| (Who::of(row, false), row.word.clone())).collect();
    let more = More { ready: Vec::new(), waiting, terminal: list.terminal, carries: list.carries.then(|| super::agent_list::foot_words(list.level)) };
    Some(Tabs { items, own: 1, more })
}

impl Tabs {
    /// What the field of the lit tab says while it is empty.
    pub(super) fn placeholder(&self, at: usize) -> String {
        match self.items.get(at) {
            Some(Tab::Agent(who)) => tr_f!("Search {} models\u{2026}", who.name),
            Some(Tab::More) => tr!("Search agents\u{2026}").to_string(),
            _ => tr!("Search starred models\u{2026}").to_string(),
        }
    }

    /// The agents of the row, the Thread's own first, and then those that the row has no room for a tab of (`More::ready`): the star tab and the stars that stand frozen for an open menu
    /// ask for every ready agent, whether or not it has a tab.
    pub(super) fn agents(&self) -> impl Iterator<Item = &Who> {
        self.items.iter().filter_map(|tab| if let Tab::Agent(who) = tab { Some(who) } else { None }).chain(self.more.ready.iter())
    }

    /// The row as it is drawn where it is `row` points wide, and where the tab that is lit (`lit`) stands in it. The row holds as many tabs as `tabs_that_fit` says, the star and the `+`
    /// among them; where the ready agents are more than the places that are left, the TAIL of the window's list has no tab and is the first rows of the `+` (`More::ready`), in the order of the
    /// list. The star, the `+`, the Thread's own agent and the lit tab never go (the tab that is lit is never the one that is cut) and the tabs that stay keep the order of the list. It is
    /// asked of the plan with every agent (`tabs`); where all of them fit, the row is that plan as it is.
    #[cfg(test)]
    pub(super) fn fitted(&self, row: f32, lit: &Tab) -> (Tabs, usize) {
        let lit_at = self.items.iter().position(|tab| tab == lit).unwrap_or(self.own);
        self.keep(tabs_that_fit(row).saturating_sub(FRAME_TABS), lit_at)
    }

    /// `fitted` for a row that has `places` for the tabs of agents (the star's and the `+`'s not among them): the Thread's own agent and the lit tab stay whatever `places` says.
    fn keep(&self, places: usize, lit_at: usize) -> (Tabs, usize) {
        let is_agent = |ix: usize| matches!(self.items.get(ix), Some(Tab::Agent(_)));
        // The two that never go first, then the agents from the head of the list while the row has a place: the star's and the `+`'s are not among the places that agents have.
        let mut stay: Vec<usize> = [self.own, lit_at].into_iter().filter(|&ix| is_agent(ix)).collect();
        stay.dedup();
        let places = places.max(stay.len());
        for ix in (0..self.items.len()).filter(|&ix| is_agent(ix)) {
            if stay.len() >= places {
                break;
            }
            if !stay.contains(&ix) {
                stay.push(ix);
            }
        }
        let mut shown = Tabs { items: Vec::with_capacity(self.items.len()), own: self.own, more: self.more.clone() };
        let mut at = lit_at;
        for (ix, tab) in self.items.iter().enumerate() {
            match tab {
                Tab::Agent(who) if !stay.contains(&ix) => shown.more.ready.push(who.clone()),
                _ => {
                    if ix == self.own {
                        shown.own = shown.items.len();
                    }
                    if ix == lit_at {
                        at = shown.items.len();
                    }
                    shown.items.push(tab.clone());
                }
            }
        }
        (shown, at)
    }

    /// The row as it is drawn where it is `row` points wide, and where the tab that is lit (`lit`) stands in it. One agent's tab says its name beside its mark, the `anchor`: the agent that was lit last
    /// (the Thread's own agent where none was), which keeps its name while the star or the `+` is lit, so that the row does not move under a press on them. `name` is how wide a name is set on that
    /// tab (the window measures it: the mark and the name are measured together, as `lit_width` takes them). That tab is given its whole width before any other is given its own: the other tabs are as wide as
    /// the room that is left allows, from `TAB_BOX` down to `LEAST_TAB`, and what has no place at that is not a tab and is a row of the `+` (`More::ready`), the tail of the list first. The star, the `+`, the
    /// Thread's own agent and the anchor never go. Where the named tab cannot stand in the one line beside the star, the Thread's own agent's tab and the `+` at their narrowest, it stands on a line of its own
    /// under them, as wide as the row.
    pub(super) fn strip(&self, row: f32, lit: &Tab, anchor: &Tab, name: &dyn Fn(&str) -> f32) -> Strip {
        let is_agent = |ix: usize| matches!(self.items.get(ix), Some(Tab::Agent(_)));
        let named_at = self.items.iter().position(|tab| tab == anchor).filter(|&ix| is_agent(ix)).unwrap_or(self.own);
        let lit_in = |tabs: &Tabs| tabs.items.iter().position(|tab| tab == lit).unwrap_or(tabs.own);
        let natural = match self.items.get(named_at) {
            Some(Tab::Agent(who)) => lit_width(name(&who.name)),
            _ => TAB_BOX,
        };
        // Beside the others: what is left of the row after the named tab and the gap next to it is shared by the star, the `+` and the agents that stay, at their narrowest. The named agent is one
        // of the agents that a row holds.
        let beside = row - natural - TAB_GAP;
        let agents = tabs_that_fit(beside).saturating_sub(FRAME_TABS).min(MOST_TABS - 1) + 1;
        let (tabs, named) = self.keep(agents, named_at);
        let others = tabs.items.len() - 1;
        if natural + others as f32 * (LEAST_TAB + TAB_GAP) <= row {
            let each = tab_width(beside, others);
            let widths = (0..tabs.items.len()).map(|ix| if ix == named { natural } else { each }).collect();
            return Strip { at: lit_in(&tabs), tabs, named, widths, own_line: false };
        }
        // Not even beside the least: the named tab has a line of its own, and the others share the line over it.
        let agents = tabs_that_fit(row).saturating_sub(FRAME_TABS).min(MOST_TABS - 1) + 1;
        let (tabs, named) = self.keep(agents, named_at);
        let each = tab_width(row, tabs.items.len() - 1);
        let widths = (0..tabs.items.len()).map(|ix| if ix == named { row } else { each }).collect();
        Strip { at: lit_in(&tabs), tabs, named, widths, own_line: true }
    }
}

/// A row of tabs as it is drawn at a width (`Tabs::strip`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Strip {
    /// The tabs that are drawn: the plan less the agents that have no room, which are rows of the `+`.
    pub(super) tabs: Tabs,
    /// The lit tab, as a place among `tabs`.
    pub(super) at: usize,
    /// The tab that says its name, as a place among `tabs`: the lit one where an agent is lit.
    pub(super) named: usize,
    /// How wide each of `tabs` is, in design points: the named agent's as wide as its mark and its whole name need.
    pub(super) widths: Vec<f32>,
    /// The named agent's tab has a line of its own, under the other tabs, for want of room beside them.
    pub(super) own_line: bool,
}

/// A model of a list, with the agent it is the model of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pick {
    pub(super) who: Who,
    pub(super) value: String,
    pub(super) title: String,
    pub(super) tip: Option<String>,
    pub(super) thinks: bool,
    /// The Thread's own agent is on it now.
    pub(super) current: bool,
}

/// One line of what the lit tab lists, in the order it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// The name of a group of models, before the first of its rows (the own agent's list only).
    Group(String),
    Rule,
    /// Fast mode of the Thread's own agent, as its list has it: the row with a switch, the first of the list.
    Fast,
    Model(Pick),
    /// The one row of an agent that has told no models: the Thread goes on with it and the menu opens on it once it is up.
    Continue(Who),
    /// A row of the `+` tab: an agent that waits for a sign-in, the Terminal, the way to add an agent.
    Door(Door),
    /// A quiet line that is no row, with the name a script knows it by: when the list of another agent's models was seen, what a choice carries.
    Said { words: String, probe: &'static str },
    /// What a query that no model has says.
    Nothing,
    /// A quiet line that is no row: the tab has nothing to list, and says why.
    Quiet(&'static str),
    /// A quiet line that is no row, with a spinner before it: the models of the agent are being read now (`models_probe`), and the row that goes on with the agent stays under it.
    Reading,
    /// A quiet line that is no row: another agent's tab has no list to show (no Thread of it has told one and none is being read), so it says why and what to do, and the row that
    /// goes on with the agent stays under it. A tab with this line has no field, there being nothing to search (`shows_field`).
    NoList(String),
    /// A quiet line that is no row: the read of another agent's models gave no list, and the line says why in a person's words (`models_probe::Why::words`). The row that goes on with the agent
    /// stays under it. A tab with this line has no field either (`shows_field`).
    Failed { words: String, who: Who },
}

impl Entry {
    /// Whether a press on the line does something: a model, Fast mode, the row of an agent that has told nothing.
    pub(super) fn is_row(&self) -> bool {
        matches!(self, Entry::Fast | Entry::Model(_) | Entry::Continue(_) | Entry::Door(_))
    }
}

/// A row of the `+` tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Door {
    /// An agent that is here and is not ready, with the quiet word at the right of its row: a choice is what the row `All agents` made of it.
    Agent { who: Who, word: String },
    /// This tab becomes a plain shell, in the same pane and folder (`agent_list::TERMINAL`).
    Terminal,
    /// The Agents page of Settings (`agent_list::ADD_AGENT`).
    Add,
    /// An agent that is ready and has no tab because the row has no room for one (`More::ready`): a press lights it, and its tab takes a place in the row; the Thread goes on with it when a model of
    /// its list, or the row that goes on with it (`Entry::Continue`), is pressed, and not at once as the door of an agent that waits for a sign-in does.
    Ready(Who),
}

impl Door {
    /// What the window is told of a press on it (`ChatEvent::PickAgent`).
    pub(super) fn id(&self) -> String {
        match self {
            Door::Agent { who, .. } | Door::Ready(who) => who.id.clone(),
            Door::Terminal => super::agent_list::TERMINAL.to_string(),
            Door::Add => super::agent_list::ADD_AGENT.to_string(),
        }
    }

    /// The words a query is looked for in.
    fn words(&self) -> &str {
        match self {
            Door::Agent { who, .. } | Door::Ready(who) => &who.name,
            Door::Terminal => tr!("Terminal"),
            Door::Add => tr!("Add an agent\u{2026}"),
        }
    }
}

/// What the window knows of the read of another agent's models, for its tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Told {
    /// Nothing is going on and nothing went wrong: a card that has no way to ask, a read that is not allowed here, one that has not been asked.
    Quiet,
    /// The read is going on.
    Reading,
    /// The read gave no list: why, in a person's words.
    Failed(String),
}

/// What the window knows when it plans a tab's list: the models the Thread's own agent lists now, what another agent listed in this run (by the key of its card:
/// `small_jobs::listed`) and the values starred for an agent (by its key, in the order they were starred).
pub(super) struct Facts<'a> {
    pub(super) own: &'a ModelControl,
    pub(super) seen: &'a dyn Fn(&str) -> Vec<(String, String)>,
    pub(super) starred: &'a dyn Fn(&str) -> Vec<String>,
    /// How long ago the list of another agent was seen, in words (`3d ago`), for the agent with this key where its list is from an earlier run and not from a Thread of this one.
    pub(super) when: &'a dyn Fn(&str) -> Option<String>,
    /// What is going on with the read of the models of the agent with this key and this name in the window: it is being read (`models_probe::reading`), it failed and why, or neither.
    pub(super) read: &'a dyn Fn(&str, &str) -> Told,
    /// How many models the Thread's own agent listed and how many of them the window was told, where its list was more than a window takes (`ChatLog::models_cut`): its tab says so once.
    pub(super) cut: Option<(usize, usize)>,
}

/// What tab `at` lists for `query`. A tab of the Thread's own agent lists what its menu of models always listed (Fast mode, the models by group, the starred ones first
/// in their group: `model_search::plan`); a tab of another agent lists the models it listed in this run, the starred ones first, or has the one row that goes on with it
/// where it listed none; the star tab lists the starred models of every agent whose list is known, each agent's own first, and no model that its agent no longer lists.
pub(super) fn entries(tabs: &Tabs, at: usize, query: &str, facts: &Facts<'_>) -> Vec<Entry> {
    match tabs.items.get(at) {
        Some(Tab::Star) => starred(tabs, query, facts),
        Some(Tab::Agent(who)) if who.own => own(who, query, facts),
        Some(Tab::Agent(who)) => other(who, query, facts),
        Some(Tab::More) => doors(&tabs.more, query),
        None => Vec::new(),
    }
}

/// Whether the head draws its field over the lit tab's list. Every tab has it but the one that says it has no list (`Entry::NoList`, `Entry::Failed`): a field over a row that goes on with the agent
/// searches nothing, and read as models that had not loaded.
pub(super) fn shows_field(entries: &[Entry]) -> bool {
    !entries.iter().any(|entry| matches!(entry, Entry::NoList(_) | Entry::Failed { .. }))
}

fn pick_of(who: &Who, row: &ModelRow) -> Pick {
    Pick { who: who.clone(), value: row.value.clone(), title: row.title.clone(), tip: row.tip.clone(), thinks: row.thinks, current: who.own && row.current }
}

fn own(who: &Who, query: &str, facts: &Facts<'_>) -> Vec<Entry> {
    let stars = who.key.map(|key| (facts.starred)(key)).unwrap_or_default();
    let lines = model_search::plan(facts.own, query);
    let lines = if stars.is_empty() { lines } else { model_stars::starred_first(lines, &stars) };
    // A catalogue of hundreds draws its first rows, the model in use and the starred ones (`model_search::capped`): the list says how many it left out, and what is typed finds them.
    let (lines, left) = model_search::capped(lines, &|row| row.current || stars.contains(&row.value));
    let out: Vec<Entry> = lines
        .into_iter()
        .filter_map(|line| match line {
            Line::Group(name) => Some(Entry::Group(name.to_string())),
            Line::Model(row) => Some(Entry::Model(pick_of(who, row))),
            Line::Rule => Some(Entry::Rule),
            Line::Fast(_) => Some(Entry::Fast),
            Line::Nothing => Some(Entry::Nothing),
            // The levels, the sizes of the window and the note are the foot under the list, made by one function for every tab (`model_menu::rows`, from the live Thread's settings under its own tab and
            // from what the agent said the last time under another: `model_menu::next_foot`): the plan of the models has none of them.
            Line::Level(_) | Line::Context(_) | Line::Note(_) => None,
            // `capped` says it with `left`, below, as the quiet line that the other cut of this list is.
            Line::More(_) => None,
        })
        .collect();
    let mut out = if out.is_empty() { vec![Entry::Quiet(tr!(NO_MODELS))] } else { out };
    if left > 0 {
        out.push(Entry::Said { words: model_search::more_words(left), probe: "chat-model-more" });
    }
    // The agent listed more models than a window takes and the list has the first of them (`ask_fit::fit_list`): the list says so once, as its last quiet line, whatever was typed, for the
    // model that was looked for may be in what was left out (and `No model matches` alone would say that the agent has none).
    out.extend(facts.cut.map(|(offered, held)| Entry::Said { words: cut_words(offered, held), probe: "chat-model-cut" }));
    out
}

/// What the list of models says where it is the first of more: how many the agent offered and how many the list has (the same shape as the card of a question that was told in part,
/// `The agent offered 40 choices; the card has the first 12`).
fn cut_words(offered: usize, held: usize) -> String {
    tr_f!("The agent offered {} models; the list has the first {}", crate::diff::thousands(offered), crate::diff::thousands(held))
}

/// What the tab of an agent that has no way to be asked for its models says: the engine's own words (`models_probe::no_list_words`), named here beside `no_list_words_of`.
pub(crate) use crate::models_probe::no_list_words;

/// `no_list_words` for the tab of `who`: where the agent's card names the command of its program that lists its models and that Cursio never ran (`VendorSpec::menu_notes`), the line says so
/// in its second sentence, so that a list that is empty has its reason in the tab (a person sees that nothing hid the list, and what would make it come). Nothing is run to find out.
pub(super) fn no_list_words_of(who: &Who) -> String {
    let command = who.key.and_then(crate::vendors::by_key).and_then(|vendor| vendor.spec().menu_notes().list_command);
    match command {
        Some(command) => tr_f!("Models appear when a Thread opens. Cursio has not run “{command}”.", command = command),
        None => no_list_words(),
    }
}

fn other(who: &Who, query: &str, facts: &Facts<'_>) -> Vec<Entry> {
    let listed = who.key.map(|key| (facts.seen)(key)).unwrap_or_default();
    if listed.is_empty() {
        // The models are being read: the list says so, and the row that goes on with the agent stays under the line (a person who has no need of a model need not wait for them).
        let told = who.key.map_or(Told::Quiet, |key| (facts.read)(key, &who.name));
        return match told {
            Told::Reading => vec![Entry::Reading, Entry::Continue(who.clone())],
            // The read gave none: a field over the one row searched nothing and read as models that had not loaded, so the tab says why, over the row.
            Told::Failed(words) => vec![Entry::Failed { words, who: who.clone() }, Entry::Continue(who.clone())],
            // Nothing is kept and nothing is being read (a card that has no way to ask for the models): the tab says when they come, over the row.
            Told::Quiet => vec![Entry::NoList(no_list_words_of(who)), Entry::Continue(who.clone())],
        };
    }
    let stars = who.key.map(|key| (facts.starred)(key)).unwrap_or_default();
    let words = model_search::words_of(query);
    // An agent whose card says that its ids are `provider/model` has its rows under the provider, as the Thread's own agent's list has them (`chat_options::providers`), and what is typed is
    // searched in the rows with the provider they stand under.
    let all: Vec<ModelRow> = listed.into_iter().map(|(value, title)| ModelRow { value, title, tip: None, thinks: false, group: String::new(), current: false }).collect();
    let rows: Vec<ModelRow> = crate::chat_options::providers::grouped(all, &who.name).into_iter().filter(|row| model_search::matches(row, &words)).collect();
    if rows.is_empty() {
        return vec![Entry::Nothing];
    }
    // A list from an earlier run says when it was seen: the agent may list other models now.
    let dated = who.key.and_then(|key| (facts.when)(key)).map(|ago| Entry::Said { words: tr_f!("As {} listed them {ago}", who.name, ago = ago), probe: "chat-model-dated" });
    if rows.iter().any(|row| !row.group.is_empty()) {
        return dated.into_iter().chain(by_provider(who, &rows, &stars)).collect();
    }
    // The starred models stand first, each side in the order the agent gave its rows (`model_stars::starred_first`).
    let (first, rest): (Vec<&ModelRow>, Vec<&ModelRow>) = rows.iter().partition(|row| stars.contains(&row.value));
    // The same cap as the Thread's own list has (`model_search::capped`): the starred ones stand first, so they are among the rows that are drawn.
    let left = rows.len().saturating_sub(model_search::MOST_DRAWN);
    let more = (left > 0).then(|| Entry::Said { words: model_search::more_words(left), probe: "chat-model-more" });
    dated.into_iter().chain(first.into_iter().chain(rest).take(model_search::MOST_DRAWN).map(|row| Entry::Model(pick_of(who, row)))).chain(more).collect()
}

/// What the `+` tab lists for `query`: the ready agents that have no tab for want of room (first, in the order of the window's list), the Terminal (for a Thread that has said nothing), the
/// agents that wait for a sign-in, `Add an agent`, and under them the quiet line that says what a choice carries. A query keeps the rows whose words have all of its words.
fn doors(more: &More, query: &str) -> Vec<Entry> {
    let words = model_search::words_of(query);
    let mut rows: Vec<Door> = more.ready.iter().cloned().map(Door::Ready).collect();
    if more.terminal {
        rows.push(Door::Terminal);
    }
    rows.extend(more.waiting.iter().map(|(who, word)| Door::Agent { who: who.clone(), word: word.clone() }));
    rows.push(Door::Add);
    rows.retain(|row| {
        let name = row.words().to_lowercase();
        words.iter().all(|word| name.contains(word.as_str()))
    });
    if rows.is_empty() {
        return vec![Entry::Nothing];
    }
    let mut out: Vec<Entry> = rows.into_iter().map(Entry::Door).collect();
    if let Some(carries) = more.carries.as_ref().filter(|_| words.is_empty()) {
        out.push(Entry::Said { words: carries.clone(), probe: "agent-list-foot" });
    }
    out
}

fn starred(tabs: &Tabs, query: &str, facts: &Facts<'_>) -> Vec<Entry> {
    let words = model_search::words_of(query);
    let mut out = Vec::new();
    for who in tabs.agents() {
        let Some(key) = who.key else { continue };
        let models: Vec<ModelRow> = if who.own {
            facts.own.rows.clone()
        } else {
            (facts.seen)(key).into_iter().map(|(value, title)| ModelRow { value, title, tip: None, thinks: false, group: String::new(), current: false }).collect()
        };
        for value in (facts.starred)(key) {
            // A star on a model that the agent no longer lists is no row: it is kept in the config and shows again if the agent lists it.
            let Some(row) = models.iter().find(|row| row.value == value) else { continue };
            // The agent's name is searched too, so that `codex` finds what is starred under Codex.
            let searched = ModelRow { group: who.name.clone(), ..row.clone() };
            if model_search::matches(&searched, &words) {
                out.push(Entry::Model(pick_of(who, row)));
            }
        }
    }
    if out.is_empty() {
        return vec![if words.is_empty() { Entry::Quiet(tr!(NO_STARS)) } else { Entry::Nothing }];
    }
    out
}

/// The rows of another agent's tab where its ids name a provider: each provider's rows stand under its name, the starred ones first in their group and the list cut where the Thread's own is
/// (`model_search::capped`), as the Thread's own agent's list has them (`own`).
fn by_provider(who: &Who, rows: &[ModelRow], stars: &[String]) -> Vec<Entry> {
    let mut lines: Vec<Line<'_>> = Vec::with_capacity(rows.len() + 8);
    let mut under = "";
    for row in rows {
        if row.group != under {
            if !row.group.is_empty() {
                lines.push(Line::Group(&row.group));
            }
            under = &row.group;
        }
        lines.push(Line::Model(row));
    }
    let lines = model_stars::starred_first(lines, stars);
    let (lines, left) = model_search::capped(lines, &|row| stars.contains(&row.value));
    let mut out: Vec<Entry> = lines
        .into_iter()
        .filter_map(|line| match line {
            Line::Group(name) => Some(Entry::Group(name.to_string())),
            Line::Model(row) => Some(Entry::Model(pick_of(who, row))),
            _ => None,
        })
        .collect();
    if left > 0 {
        out.push(Entry::Said { words: model_search::more_words(left), probe: "chat-model-more" });
    }
    out
}

/// What tells a line of a tab's list from every other across a change of the list: the agent and the value of a model, the agent of the row that goes on with it, the door of the `+` tab,
/// and Fast mode (one letter for the kind of each: `m`, `c`, `d`, `f`). A line that is no row has none. The light of the list is kept by it and not by the place of the line, so that a catalogue that is read again, or a model that comes in above
/// the lit one, leaves the light on the row that was pointed at, and a row that went leaves none lit (nobody takes a model they did not point at).
pub(super) fn identity(entry: &Entry) -> Option<String> {
    match entry {
        Entry::Model(pick) => Some(format!("m\u{1f}{}\u{1f}{}", pick.who.id, pick.value)),
        Entry::Continue(who) => Some(format!("c\u{1f}{}", who.id)),
        Entry::Door(door) => Some(format!("d\u{1f}{}", door.id())),
        Entry::Fast => Some("f".to_string()),
        _ => None,
    }
}

/// The rows of the Thread's own list in the order `before` had them, and the rows that are new after those, in the order they were told: while words are typed an agent that tells its catalogue
/// again (a model that comes, one that goes) must not shuffle the list under the hand that is on it. A row that is no more is gone.
pub(super) fn keep_order(before: &[ModelRow], now: Vec<ModelRow>) -> Vec<ModelRow> {
    let place = |row: &ModelRow| before.iter().position(|old| old.value == row.value);
    let (mut known, new): (Vec<ModelRow>, Vec<ModelRow>) = now.into_iter().partition(|row| place(row).is_some());
    known.sort_by_key(place);
    known.extend(new);
    known
}

/// Where the first arrow down lands when no row is lit and nothing is typed: on the model in use where the tab lists it, so that the walk goes on from the row that is chosen. None where a row is lit
/// already, where words are typed, or where the tab has no model in use (another agent's), and the arrow goes where it always went.
pub(super) fn first_arrow(plan: &[Entry], lit: Option<usize>, query: &str) -> Option<usize> {
    if lit.is_some() || !query.trim().is_empty() {
        return None;
    }
    plan.iter().position(|entry| matches!(entry, Entry::Model(pick) if pick.current))
}

/// The rows of the first menu for an agent whose menu has the tab row: the models are the lit tab's list, so there is no row `Model`, for omp as for every other agent (a row
/// that opened omp's window of models beside that list was a second place to choose the same model; the window stays on the `model` tab of omp's settings); every other row is
/// as `model_menu::rows` says. For a menu with no tab row it is `rows` itself.
pub(super) fn rows_for(control: &ModelControl, tabbed: bool) -> Vec<model_menu::Row> {
    let mut rows = model_menu::rows(control);
    if tabbed {
        rows.retain(|row| row.part != Part::Model);
    }
    rows
}

/// Whether the model that a tab offered goes along with the switch of the agent: the agent's card names a flag that starts it with a model (`takes_a_model`,
/// `terminal_picks.model` with `terminal_model_flag`) and the model is one of the values the window saw the agent list (`seen`: `small_jobs::is_listed`, none where it
/// saw no list). A model that the card cannot start with, or that no list gave, is never put on the line: the new agent starts at its own default.
pub(crate) fn carries(takes_a_model: bool, seen: Option<bool>) -> bool {
    takes_a_model && seen == Some(true)
}

/// How many lines the Thread's own agent's tab lists with nothing typed: what the list of the row `Model` listed (Fast mode, the names of the groups, the models).
pub(super) fn own_lines(control: &ModelControl) -> usize {
    model_search::plan(control, "").iter().filter(|line| matches!(line, Line::Group(_) | Line::Model(_) | Line::Rule | Line::Fast(_))).count()
}

/// How many rows tall the Thread's own tab is under the field: as many as its agent lists, at least `LEAST_ROWS` and at most `LIST_ROWS`. This is the height that the menu is held to under every tab
/// (`newroom::menus::first_tabbed`); the tab of another agent that lists more is taller than that, up to `GROW_ROWS` (`rows_shown`), and the menu grows with it, upward from its chip.
pub(super) fn list_rows(control: &ModelControl) -> usize {
    own_lines(control).clamp(LEAST_ROWS, LIST_ROWS)
}

/// How many rows tall the lit tab's list is: as many as it lists (`lines`, with nothing typed in the field, which would move it), at least `LEAST_ROWS` where it draws the field (a tab with none is
/// as tall as what it says, one row at the least) and at most `most`: a tab that lists more scrolls, by the wheel and by the keys, and one that lists fewer is as tall as its rows are.
pub(super) fn rows_shown(lines: usize, field: bool, most: usize) -> usize {
    lines.clamp(if field { LEAST_ROWS.min(most) } else { 1 }, most)
}

/// Where a key goes next in the list of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// To a row of the list, or to none: up from the first row is the field.
    Row(Option<usize>),
    /// Out of the list, to the rows of the menu below it (`1`) or to the head above it (`-1`): a walk that comes off the list at either end is the menu's.
    Out(isize),
}

/// Where Down (`down`) or Up goes from the line `lit` among `rows`, the places in the plan of the lines that can be lit, in order: through every one of them, one at a time.
pub(super) fn next_lit(rows: &[usize], lit: Option<usize>, down: bool) -> Next {
    let at = lit.and_then(|lit| rows.iter().position(|&ix| ix == lit));
    match (at, down) {
        (None, true) => rows.first().map_or(Next::Out(1), |&first| Next::Row(Some(first))),
        (None, false) => Next::Out(-1),
        (Some(at), true) if at + 1 < rows.len() => Next::Row(Some(rows[at + 1])),
        (Some(_), true) => Next::Out(1),
        (Some(at), false) => Next::Row(if at == 0 { None } else { Some(rows[at - 1]) }),
    }
}

/// Where the keys that go to an end of the list or by a page (`controls::step`: `home`, `end`, `pageup`, `pagedown`) leave the light, from the line `lit` among `rows`, the places in the plan of the lines
/// that can be lit: a row of the list, with nothing lit counted as the first. The walk stops at the ends, where an arrow comes off the list (`next_lit`). None where the list has no row.
pub(super) fn edge_lit(rows: &[usize], lit: Option<usize>, key: &str) -> Option<usize> {
    let at = lit.and_then(|lit| rows.iter().position(|&ix| ix == lit)).unwrap_or(0);
    rows.get(crate::controls::step(at, key, rows.len(), crate::controls::PAGE)).copied()
}

/// How tall the head is when its list shows `rows` rows: the row of tabs, a hairline, the field's row and the list (a row and its gap each, less the gap after the last).
pub(super) fn head_height(rows: usize) -> f32 {
    TAB_BOX + 1.0 + WELL + rows as f32 * ROW_PITCH - 2.0
}

/// How long a Thread that a row of the tabs switched waits for its model chip to be drawn before the window stops wanting its first menu opened: the agent takes a moment to
/// say what it has (the chip is drawn from that), and a person who went to another tab meanwhile is not met by a menu that opens by itself much later.
pub const WISH_FOR: Duration = Duration::from_secs(20);

/// Whether the first menu of the model opens by itself, once, for a Thread that a row of the tabs switched to another agent and that carried no model: the person is to choose the
/// model of the new agent, and the menu is where they were. `Idle` is the usual; `Asked` is the window's word, and when it was said; `Open` is a menu that was let open and that
/// the chip holds open until it is dismissed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wish {
    #[default]
    Idle,
    Asked(Instant),
    Open,
}

impl Wish {
    /// What the wish is after the chip was drawn at `now`, and whether this is the draw that lets the menu open. A wish opens the menu at the first draw of the chip, unless the person
    /// has begun to write in the field (a menu that took the keyboard would take what they type) or the wish is old (`WISH_FOR`).
    pub fn at_draw(self, now: Instant, typing: bool) -> (Wish, bool) {
        match self {
            Wish::Idle => (Wish::Idle, false),
            Wish::Open => (Wish::Open, false),
            Wish::Asked(at) if typing || now.saturating_duration_since(at) > WISH_FOR => (Wish::Idle, false),
            Wish::Asked(_) => (Wish::Open, true),
        }
    }

    /// Whether the chip holds the menu open while it is drawn.
    pub fn held(self) -> bool {
        self == Wish::Open
    }
}

#[cfg(test)]
mod fit_tests;
#[cfg(test)]
mod strip_tests;
#[cfg(test)]
mod tests;

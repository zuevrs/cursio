//! The tab row of the first menu (`design50b_model_menu_agent_tabs`, the owner's A833: "и выбор агента и модели удобнее"): ONE menu chooses the agent and the model.
//! A star tab and then one tab for each agent that is READY (the agents that the `+` menu and the first screen call ready: here, not asked to sign in, not
//! failed), the agent the Thread is with first and lit; under the row a field that searches the lit tab's models, and under the field the models of the lit tab.
//!
//! This file is the plan as plain data, so that every agent of `chat_options::fixtures` is tested without a window: which tabs there are (`tabs`), what the
//! lit tab lists for a query (`entries`), which rows the first menu keeps under the tab row (`rows_for`) and whether a model goes along with a switch of the
//! agent (`carries`). `model_menu::tabs_view` draws it.
//!
//! What the window knows of ANOTHER agent's models is only what a Thread of that agent listed in this run (`small_jobs::listed`): nothing is kept on disk and no
//! card carries a list. A tab of an agent that has told nothing has no list to show and no list is made up: it has the one row `Continue with Codex`.

use super::agent_list::{AgentList, AgentRow};
use super::model_menu::{self, Part};
use super::{model_search, model_stars};
use crate::chat_options::{ModelControl, ModelRow};
use model_search::Line;
use std::time::{Duration, Instant};

/// What a tab of an agent that has told no models says on its one row, before the agent's name.
pub(super) const CONTINUE_WITH: &str = "Continue with";
/// What the star tab says while nothing is starred in the lists that are known.
pub(super) const NO_STARS: &str = "Star a model to keep it here";
/// What the lit tab says where its agent has no model to choose.
pub(super) const NO_MODELS: &str = "No model to choose";

/// How many rows of the lit tab's list the menu shows before the list scrolls: the rows under the field, which are as many as a hand can reach without the list
/// taking more than half of a pane that is not tall.
pub(super) const LIST_ROWS: usize = 7;
/// The fewest rows the list under the field is tall in, whatever the agent lists.
pub(super) const LEAST_ROWS: usize = 3;
/// How tall a tab is: a mark of a compact size with room for the pointer. `model_menu::tabs_view` draws the row with it and `newroom::menus::first_tabbed` counts it.
pub(super) const TAB_BOX: f32 = 32.0;
/// How tall a row of the list is with the gap that follows it (a row is `MENU_ROW`, and the gap of the list is 2).
pub(super) const ROW_PITCH: f32 = crate::controls::MENU_ROW + 2.0;
/// What the field's well takes of the head: its own height and the air over it and under it.
pub(super) const WELL: f32 = model_search::FIELD + 2.0 * super::S1;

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
}

impl Who {
    fn of(row: &AgentRow, own: bool) -> Who {
        Who { id: row.id.clone(), name: row.name.clone(), key: crate::vendors::by_name(&row.name).map(|vendor| vendor.spec().key), own }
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
}

/// The row of tabs: the star first, then the agent the Thread is with, then the other agents that are ready, in the order of the window's own list of agents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tabs {
    pub(super) items: Vec<Tab>,
    /// Which tab is the Thread's own agent: the one that is lit when the menu opens.
    pub(super) own: usize,
}

/// The tabs of a Thread's first menu, from the list of agents the window gives (`agent_list`). None where fewer than two agents are ready: a menu with nobody to
/// switch to has no tab row and is the menu it was. A ready agent is one the list has with no word at its right (`Sign in`, `Failed`); the agent in use is
/// one whatever its word, because the Thread is with it. An agent that waits for a sign-in has no tab and stays in the list that the row `All agents` opens.
pub(super) fn tabs(list: &AgentList) -> Option<Tabs> {
    let ready: Vec<&AgentRow> = list.rows.iter().filter(|row| row.in_use || row.word.is_empty()).collect();
    let mut agents: Vec<Who> = Vec::new();
    match ready.iter().find(|row| row.in_use) {
        Some(row) => agents.push(Who::of(row, true)),
        // The agent of the Thread is none of the list's rows (a program a person's own config names): it is still the one the Thread is with.
        None if !list.current.is_empty() => {
            agents.push(Who { id: String::new(), name: list.current.clone(), key: crate::vendors::by_name(&list.current).map(|vendor| vendor.spec().key), own: true })
        }
        None => return None,
    }
    agents.extend(ready.iter().filter(|row| !row.in_use).map(|row| Who::of(row, false)));
    if agents.len() < 2 {
        return None;
    }
    let mut items = vec![Tab::Star];
    items.extend(agents.into_iter().map(Tab::Agent));
    Some(Tabs { items, own: 1 })
}

impl Tabs {
    /// What the field of the lit tab says while it is empty.
    pub(super) fn placeholder(&self, at: usize) -> String {
        match self.items.get(at) {
            Some(Tab::Agent(who)) => format!("Search {} models\u{2026}", who.name),
            _ => "Search starred models\u{2026}".to_string(),
        }
    }

    /// The agents of the row, the Thread's own first.
    pub(super) fn agents(&self) -> impl Iterator<Item = &Who> {
        self.items.iter().filter_map(|tab| if let Tab::Agent(who) = tab { Some(who) } else { None })
    }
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
    /// What a query that no model has says.
    Nothing,
    /// A quiet line that is no row: the tab has nothing to list, and says why.
    Quiet(&'static str),
}

impl Entry {
    /// Whether a press on the line does something: a model, Fast mode, the row of an agent that has told nothing.
    pub(super) fn is_row(&self) -> bool {
        matches!(self, Entry::Fast | Entry::Model(_) | Entry::Continue(_))
    }
}

/// What the window knows when it plans a tab's list: the models the Thread's own agent lists now, what another agent listed in this run (by the key of its card:
/// `small_jobs::listed`) and the values starred for an agent (by its key, in the order they were starred).
pub(super) struct Facts<'a> {
    pub(super) own: &'a ModelControl,
    pub(super) seen: &'a dyn Fn(&str) -> Vec<(String, String)>,
    pub(super) starred: &'a dyn Fn(&str) -> Vec<String>,
}

/// What tab `at` lists for `query`. A tab of the Thread's own agent lists what its menu of models always listed (Fast mode, the models by group, the starred ones first
/// in their group: `model_search::plan`); a tab of another agent lists the models it listed in this run, the starred ones first, or has the one row that goes on with it
/// where it listed none; the star tab lists the starred models of every agent whose list is known, each agent's own first, and no model that its agent no longer lists.
pub(super) fn entries(tabs: &Tabs, at: usize, query: &str, facts: &Facts<'_>) -> Vec<Entry> {
    match tabs.items.get(at) {
        Some(Tab::Star) => starred(tabs, query, facts),
        Some(Tab::Agent(who)) if who.own => own(who, query, facts),
        Some(Tab::Agent(who)) => other(who, query, facts),
        None => Vec::new(),
    }
}

fn pick_of(who: &Who, row: &ModelRow) -> Pick {
    Pick { who: who.clone(), value: row.value.clone(), title: row.title.clone(), tip: row.tip.clone(), thinks: row.thinks, current: who.own && row.current }
}

fn own(who: &Who, query: &str, facts: &Facts<'_>) -> Vec<Entry> {
    let stars = who.key.map(|key| (facts.starred)(key)).unwrap_or_default();
    let lines = model_search::plan(facts.own, query);
    let lines = if stars.is_empty() { lines } else { model_stars::starred_first(lines, &stars) };
    let out: Vec<Entry> = lines
        .into_iter()
        .filter_map(|line| match line {
            Line::Group(name) => Some(Entry::Group(name.to_string())),
            Line::Model(row) => Some(Entry::Model(pick_of(who, row))),
            Line::Rule => Some(Entry::Rule),
            Line::Fast(_) => Some(Entry::Fast),
            Line::Nothing => Some(Entry::Nothing),
            // The levels, the sizes of the window and the note belong to other lists: the plan of the models has none of them.
            Line::Level(_) | Line::Context(_) | Line::Note(_) => None,
        })
        .collect();
    if out.is_empty() { vec![Entry::Quiet(NO_MODELS)] } else { out }
}

fn other(who: &Who, query: &str, facts: &Facts<'_>) -> Vec<Entry> {
    let listed = who.key.map(|key| (facts.seen)(key)).unwrap_or_default();
    if listed.is_empty() {
        return vec![Entry::Continue(who.clone())];
    }
    let stars = who.key.map(|key| (facts.starred)(key)).unwrap_or_default();
    let words = model_search::words_of(query);
    let rows: Vec<ModelRow> = listed
        .into_iter()
        .map(|(value, title)| ModelRow { value, title, tip: None, thinks: false, group: String::new(), current: false })
        .filter(|row| model_search::matches(row, &words))
        .collect();
    if rows.is_empty() {
        return vec![Entry::Nothing];
    }
    // The starred models stand first, each side in the order the agent gave its rows (`model_stars::starred_first`).
    let (first, rest): (Vec<&ModelRow>, Vec<&ModelRow>) = rows.iter().partition(|row| stars.contains(&row.value));
    first.into_iter().chain(rest).map(|row| Entry::Model(pick_of(who, row))).collect()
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
        return vec![if words.is_empty() { Entry::Quiet(NO_STARS) } else { Entry::Nothing }];
    }
    out
}

/// The rows of the first menu for an agent whose menu has the tab row: the models are the lit tab's list, so there is no row `Model`; every other row is as
/// `model_menu::rows` says. For a menu with no tab row it is `rows` itself. `model_door` is for the agent whose own window of models stands in the row's place
/// (omp: `ModelMenu::opens_the_model_window`): its row stays, as the door to that window, and the tab lists the models as well.
pub(super) fn rows_for(control: &ModelControl, tabbed: bool, model_door: bool) -> Vec<model_menu::Row> {
    let mut rows = model_menu::rows(control);
    if tabbed && !model_door {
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

/// How many rows tall the list under the field is, for every tab: as many as the Thread's own agent lists, at least `LEAST_ROWS` and at most `LIST_ROWS`. Every tab's list is
/// this tall (a tab with fewer rows leaves room, one with more scrolls), so that the menu keeps its height while the tabs are walked: it opens upward from its chip, and a
/// menu that grew and shrank would move its top edge under the pointer.
pub(super) fn list_rows(control: &ModelControl) -> usize {
    own_lines(control).clamp(LEAST_ROWS, LIST_ROWS)
}

/// How tall the head is when its list shows `rows` rows: the row of tabs, a hairline, the field's well and the list (a row and its gap each, less the gap after the last).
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
mod tests;

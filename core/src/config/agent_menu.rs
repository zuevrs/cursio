//! Which agents the `+` menu lists, and in what order (`[agent_menu]`: `order` and `hidden`). Both name an agent by the id that the catalogue gives it (`catalogue::Entry::id`:
//! `claude-code`, `codex` ...), which is what a row of the list carries (`AgentRow::id`) and what the memory of the agent used last in a folder keeps. The table is the person's
//! own: the page of one agent writes it (`config_edit::Pick::AgentMenuOrder` and `Pick::AgentMenuHidden`) and a file written by hand is read the same way. Left out, the list is
//! what it always was: the agent in use, the default, the one used last in the folder, then the ones that are ready, the ones that wait for a sign-in and the ones that are only found.
//!
//! `order` is the person's own order. An agent that it names stands where it says, after the agent in use and the default (those two lead where they can be started); an agent that it
//! does not name keeps its usual place, after the ones that it names. `hidden` leaves an agent out of the list, except where a Thread is with it now: that one stays a row, as an agent
//! that was uninstalled under an open Thread does. Nothing here installs or removes an agent, and Settings still lists every one of them, so that a hidden one can be shown again.

use super::*;

/// How many agents either list may name: a hand-made file is held to what a catalogue can hold.
pub const MOST_AGENTS: usize = 64;
/// How long the id of an agent may be.
const MOST_ID_CHARS: usize = 64;

/// What the person said of the agents of the `+` menu. Both lists are empty where the person has said nothing.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AgentMenu {
    /// The agents in the order the person wants them, by id. Empty: the usual order.
    pub order: Vec<String>,
    /// The agents that are left out of the list, by id. Empty: every agent that is here is listed.
    pub hidden: Vec<String>,
}

impl AgentMenu {
    /// Whether the table says nothing at all.
    #[cfg(any(test, test_support))] // only its tests call it: no code of the app asks whether the whole table is empty
    pub fn is_empty(&self) -> bool {
        self.order.is_empty() && self.hidden.is_empty()
    }

    /// Whether the agent with this id is left out of the list.
    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|one| one == id)
    }

    /// Where the person put the agent: its place in `order`, and after every place for one that `order` does not name.
    pub fn place_of(&self, id: &str) -> usize {
        self.order.iter().position(|one| one == id).unwrap_or(usize::MAX)
    }

    /// The ids as the list stands them, given in the catalogue's order: the ones that `order` names first, as it says, the rest in the order they came in.
    pub fn arranged(&self, ids: &[String]) -> Vec<String> {
        let mut shown = ids.to_vec();
        shown.sort_by_key(|id| self.place_of(id));
        shown
    }

    /// What `order` says when the agent `id` is put at `place` (0 is the first) of the list of `ids` as it stands now. Every id of the list is named then, so that the place is kept as agents come
    /// and go; an agent that `order` names and that is not in `ids` (it is not here now) stays named, after the others.
    pub fn moved(&self, ids: &[String], id: &str, place: usize) -> Vec<String> {
        let mut shown = self.arranged(ids);
        shown.retain(|one| one != id);
        shown.insert(place.min(shown.len()), id.to_string());
        shown.extend(self.order.iter().filter(|one| !ids.contains(one) && one.as_str() != id).cloned());
        shown.truncate(MOST_AGENTS);
        shown
    }

    /// What `hidden` says when the agent `id` is hidden, or shown again.
    pub fn with_hidden(&self, id: &str, hidden: bool) -> Vec<String> {
        let mut list: Vec<String> = self.hidden.iter().filter(|one| one.as_str() != id).cloned().collect();
        if hidden {
            list.push(id.to_string());
        }
        list.truncate(MOST_AGENTS);
        list
    }
}

/// One list as the window works with it: each id trimmed and kept once, in the order it was said, those that cannot be an id left out, at most `MOST_AGENTS` of them.
fn tidy(list: &mut Vec<String>) {
    let mut kept: Vec<String> = Vec::new();
    for id in std::mem::take(list) {
        let id = id.trim().to_string();
        let plain = !id.is_empty() && id.chars().count() <= MOST_ID_CHARS && !id.contains(char::is_control);
        if plain && !kept.contains(&id) && kept.len() < MOST_AGENTS {
            kept.push(id);
        }
    }
    *list = kept;
}

/// Brings the table of a file to what the window works with.
pub(super) fn settle(menu: &mut AgentMenu) {
    tidy(&mut menu.order);
    tidy(&mut menu.hidden);
}

//! The agents that `Ask an agent to review…` lists for a Thread: the ones the first screen serves, those that are here and not known to be signed out (`welcome::plan::served`,
//! the plan's own list, which this does not rule on again), each as the catalogue's entry that speaks to a Thread, the Thread's own agent last and said to be the same.
//! What a choice does is the Thread's (`chat_ui::reviewer`); this is the part that only the window knows.

use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::chat_ui::reviewer::Candidate;
use crate::welcome::Agent;

/// The candidates for the agents that are `ready` (in the order the first screen has them), found among the catalogue's `entries`: the entry of the agent that
/// speaks to a Thread and that `can_start`. An agent with no such entry is left out, for there is nothing to start. `who` is the agent the Thread is with, which is
/// listed last and marked.
///
/// Each carries the line that starts it as a reviewer: its card's way that only reads, put on the catalogue's own line (`reviewer::review_line`). An agent whose card has no
/// such way is still a row, but one that cannot be chosen, and the tip says why: it is never started with more than reading.
pub(super) fn choices_of(entries: &[catalogue::Entry], ready: &[Agent], who: &str, can_start: &dyn Fn(&catalogue::Entry) -> bool) -> Vec<Candidate> {
    let list = ready
        .iter()
        .filter_map(|agent| {
            let entry = entries.iter().find(|entry| entry.kind == EntryKind::Acp && crate::vendors::by_name(&entry.name) == Some(agent.id()) && can_start(entry))?;
            let (line, refused) = match crate::chat_ui::reviewer::review_line(&entry.start_line(), &entry.name, agent.spec()) {
                Ok(line) => (Some(line), None),
                Err(why) => (None, Some(why)),
            };
            Some(Candidate { id: entry.id.clone(), name: entry.name.clone(), same: super::agent_switch::same_agent(entry, who), refused, line })
        })
        .collect();
    crate::chat_ui::reviewer::in_order(list)
}

impl Workspace {
    /// The agents that can be asked to review a turn of the Thread in `id`, as the list shows them. Read when a person presses `Ask an agent to review…`, never while a frame is
    /// drawn: it looks at the disk for each agent's program.
    pub(super) fn review_choices_for(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<Candidate> {
        let who = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().map(|log| log.who.clone())).unwrap_or_default();
        let merged = catalogue::merged(&self.config);
        let dirs = agents::search_dirs_within();
        // Here and not known to be signed out: an agent that is only found (its card has no command to say) is listed as a ready one is (b4738 made the first screen's `ready` the stricter).
        let ready = crate::welcome::plan::served(&crate::firstrun::rows(&self.config.agent_program));
        choices_of(&merged.entries, &ready, &who, &|entry| catalogue::standing(entry, &dirs, &self.found).can_start())
    }
}

#[cfg(test)]
mod tests;

//! The keys that go from agent to agent. `Next agent` and `Previous agent` (b3590) walk the tabs that have an agent in them one by one, in the order the next tab is walked in, and go
//! round at the ends; where the keyboard types the arrow is the field's and the key does nothing.

use super::*;
use crate::keymap::modes::{self, Place};

/// The tab that is `delta` places on from `active` along `order` (the places of the tabs in the order they are walked in), among the tabs that `has_agent` says have an agent: past the last it is
/// the first again, and none when no other tab has one. A tab in front that is not in `order` (one folded away) is walked from as if it stood before the first, and after the last on the way back.
pub(super) fn agent_step(order: &[usize], active: usize, delta: isize, has_agent: impl Fn(usize) -> bool) -> Option<usize> {
    let count = order.len() as isize;
    let from = order.iter().position(|ix| *ix == active).map_or(if delta > 0 { -1 } else { count }, |at| at as isize);
    (1..=count).map(|step| order[(from + delta * step).rem_euclid(count) as usize]).find(|ix| *ix != active && has_agent(*ix))
}

impl Workspace {
    /// The tabs that have an agent in them, as places in `tabs`: a pane that `agents` lists, in whichever tab it stands. The page of a new tab is nobody's, and so is a pane whose program has ended.
    pub(super) fn tabs_with_agents(&self, cx: &gpui_kit::App) -> Vec<usize> {
        let agents = self.agents(cx);
        let runs = |id: &PaneId| agents.iter().any(|agent| agent.key == (self.machine.clone(), *id));
        (0..self.tabs.len()).filter(|ix| self.float.panes(&self.tabs[*ix]).iter().any(runs)).collect()
    }

    /// `Next agent` and `Previous agent`: the tab with an agent in it that is next along the list at the side (by project) or the strip, and past the last the first.
    pub(super) fn step_agent(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let with_agents = self.tabs_with_agents(cx);
        let order = self.listed_tabs(window, cx).unwrap_or_else(|| (0..self.tabs.len()).filter(|ix| !self.tab_folded(*ix)).collect());
        if let Some(ix) = agent_step(&order, self.active, delta, |ix| with_agents.contains(&ix)) {
            self.select_tab_at(ix, window, cx);
        }
    }

    /// The key of `Next agent` or `Previous agent`. Where the keyboard types (a field of the window, a Thread's input, a program that has the keys of its pane) the arrow is for what is typed
    /// to, so the key is not used up here: it goes on.
    fn agent_key(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if modes::place(|word| window.context_stack().iter().any(|context| context.contains(word))) != Place::Free {
            cx.propagate();
            return;
        }
        self.run_command(command, window, cx);
    }

    pub(super) fn on_next_agent(&mut self, _: &NextAgent, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_key(Command::NextAgent, window, cx);
    }

    pub(super) fn on_previous_agent(&mut self, _: &PreviousAgent, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_key(Command::PreviousAgent, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_goes_round_over_the_tabs_that_have_an_agent_and_never_stops_where_it_stands() {
        let order = [0, 1, 2, 3, 4];
        let agents = |ix: usize| ix == 1 || ix == 3;
        assert_eq!(agent_step(&order, 1, 1, agents), Some(3));
        assert_eq!(agent_step(&order, 3, 1, agents), Some(1), "past the last it is the first again");
        assert_eq!(agent_step(&order, 1, -1, agents), Some(3), "and before the first it is the last");
        assert_eq!(agent_step(&order, 0, 1, agents), Some(1), "from a tab with no agent, the next one that has one");
        assert_eq!(agent_step(&order, 4, 1, agents), Some(1));
        assert_eq!(agent_step(&order, 2, -1, agents), Some(1));
        assert_eq!(agent_step(&order, 1, 1, |ix| ix == 1), None, "an agent that stands alone has no other to go to");
        assert_eq!(agent_step(&[], 0, 1, agents), None, "no tab at all");
        // The tab in front may be none of those that are walked (it is folded away): the walk starts before the first, or after the last on the way back.
        assert_eq!(agent_step(&[1, 2, 3], 7, 1, agents), Some(1));
        assert_eq!(agent_step(&[1, 2, 3], 7, -1, agents), Some(3));
    }
}
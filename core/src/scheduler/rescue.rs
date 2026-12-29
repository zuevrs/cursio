//! The Automations that wait for an agent to fail (`on agent_failed "NAME/SEAT"`): what starts is a rescuer, ONCE for each failure of a seat. A seat that fails again straight after its rescuer, with no turn
//! finished in between, gets no second one, so that a rescuer and a worker that fails every time are no loop, and the history says that a rescuer was not started. The seats of a rescuer's own runs are never
//! watched by the Automation that started it (the rule of every event of an agent), and Automations that rescue each other's seats are cut as the ones that follow each other are (`CHAIN_CAP`); an
//! Automation whose runs fail over and over is switched off by the guard like any other.

use super::*;

/// How many failures that nobody has asked for the host of the server keeps between two looks, so that a flood of them must not grow it. When no Automation waits for one, the look takes them and
/// lets them go (`Engine::follow`), and a server with nothing going is not looked at, so it is told nothing.
pub(super) const MOST_TOLD: usize = 64;

/// How many rescuers are remembered at once, the oldest dropped first: a seat is forgotten when it finishes a turn, and one that never does stays in the list.
const MOST_REMEMBERED: usize = 256;

/// Keeps the name of a pane whose agent failed, the newest last, and drops the oldest of what nobody asked for.
pub(super) fn tell(failed: &mut Vec<String>, pane: &str) {
    failed.push(pane.to_string());
    if failed.len() > MOST_TOLD {
        let extra = failed.len() - MOST_TOLD;
        failed.drain(..extra);
    }
}

impl Engine {
    /// The agent in `pane` finished a turn: it works again, so a failure of it from now on is a new one that gets a rescuer of its own.
    pub(super) fn forgive(&mut self, pane: &str) {
        self.rescued.retain(|(_, rescued)| !rescued.eq_ignore_ascii_case(pane));
    }

    /// The agent in `pane` stopped because something went wrong: each Automation that waits for it (`on agent_failed`) starts its rescuer, once. Not when the pane is a run of that very Automation,
    /// not when a rescuer was started for the pane already and the pane has finished no turn since, and not when the chain of Automations that lead to the pane has used the Automation up (`CHAIN_CAP`);
    /// the last two are told in the history as a run that was skipped. One that waits for the run before it, or is skipped for it, has started nothing, and the pane may be rescued by it later.
    pub(super) fn rescue(&mut self, pane: &str, now: Unix, host: &mut dyn Host) {
        let chain = self.chain_of(pane);
        let hits: Vec<usize> = (0..self.slots.len())
            .filter(|&i| {
                let slot = &self.slots[i];
                // The runs of an Automation do not start it again, so a rescuer that fails is not rescued by itself.
                let own = pane.split_once('/').is_some_and(|(front, _)| is_run_of(front, &slot.schedule.name));
                match &slot.spec {
                    Spec::AgentFailed { rig, seat } => slot.schedule.enabled && !own && is_seat(pane, rig, seat),
                    _ => false,
                }
            })
            .collect();
        for i in hits {
            let name = self.slots[i].schedule.name.clone();
            if self.rescued.iter().any(|(rescuer, rescued)| *rescuer == name && rescued.eq_ignore_ascii_case(pane)) {
                self.skip(&name, "agent_failed", now, format!("{pane} failed again before it finished a turn, and a seat is rescued once until it does"));
                continue;
            }
            let times = chain.iter().filter(|link| **link == name).count();
            if times >= CHAIN_CAP {
                self.skip(&name, "agent_failed", now, format!("it already started {times} times in this chain of Automations that follow one another, and the chain stops here"));
                continue;
            }
            let mut chain = chain.clone();
            chain.push(name.clone());
            if self.fire_in(i, "agent_failed", now, host, chain) {
                self.rescued.push((name, pane.to_string()));
                if self.rescued.len() > MOST_REMEMBERED {
                    self.rescued.remove(0);
                }
            }
        }
    }
}

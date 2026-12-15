//! Which agent the first run sets up and fetches for: the person's choice, kept by the agent's stable id.
//!
//! Until the screen asks, one switch plans every agent that Continue can write for (`plan::plan`), so a Mac with Claude Code and Codex on it has both given hooks, a skill and a
//! download when the person meant one. A `Choice` narrows that plan to one agent or to nobody, and the narrowed plan is the one thing that Continue writes by (`write`), puts the
//! adapters on this computer by (`Plan::adapters`) and ends the card by, so that the agents that were written for and the agents that were fetched for cannot differ.
//!
//! The choice is an `Agent`, never the place of a row: the rows are looked at again and may come in another order, and a late answer of a program changes how an agent stands and not
//! which agent was chosen. A chosen agent that Continue cannot write for (not here, signed out, its program cannot be run) has a plan of nothing: no other agent stands in for it,
//! however ready, and no agent is ever chosen for the person.
//!
//! HOW THE SCREEN CALLS IT. `WelcomeView` keeps a `Choice`, `Everyone` until the screen asks, and every plan of the card is `choice.plan(rows, switch_on)`: Continue writes by it
//! (`write`), fetches adapters by `plan.adapters()`, and Esc fetches by `choice.escape_plan(rows)`. A screen that asks calls `WelcomeView::choose(agent)` when the person picks an agent
//! and `WelcomeView::opt_out()` when they skip or opt out, and starts the card at `opt_out()` so that nothing is written before the person has picked (no invisible opt-in). Until
//! that screen is there the two variants and the two calls are built for the tests alone (`#[cfg(test)]`, as `dead_rules` asks of what no window calls yet) and the card does what it
//! always did. The screen that asks removes those attributes (`rg 'until the screen that asks' src` finds each of them, and `rg 'cfg\(test\)' src/welcome/choice.rs` the variants) and
//! deletes `Everyone`.
//!
//! WHAT IT WOULD CHANGE. Before Continue, `WelcomeView::planned_changes()` (`changes(plan, places)` here) says what the press will write for the plan as it stands: one `Changes` for each
//! agent of it and none for any other, with the folders it makes, the links of the skill it makes or takes away, the file that gets the hooks with the writer's own dry run of it (`Put`s, in
//! the order they are written), whether the note at the start of a session is given, and the adapter that is fetched. It is read from the plan of the skill and the dry runs of the hooks
//! that the write itself runs (`agents_page::would_put_in`) and writes nothing. Each `Put` says whose folder it is in: all are the chosen agent's own but one, OpenCode's own link of the
//! skill, which goes when Claude Code is chosen (OpenCode reads Claude Code's). What the person is shown is `changes` of the same `choice.plan(rows, switch_on)` that the press writes by.
//! A window reaches `Changes` and `changes` through `testkit::welcome::choice` while they are test-only, and by their own paths once the screen that asks calls them.

use super::Agent;
use super::plan::{self, Plan};
use crate::firstrun::Row;
#[cfg(all(test, feature = "gui"))]
use crate::settings_ui::agents_page::{self, Places, PutIn};

/// Who the first run is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// Nothing has been asked yet: the one switch of the card decides, and it plans for every agent that Continue can write for, as it always did. Esc still puts the adapters of the agents that
    /// are here on this computer (b4749). A screen that asks starts at `Nobody`, and this goes with the switch.
    #[default]
    Everyone,
    /// The person skipped or opted out: nothing is written for any agent and nothing is fetched, by Continue or by Esc.
    #[cfg(test)]
    Nobody,
    /// The one agent the person chose, by its stable id: it alone is written for and fetched for, and when it cannot be (yet) nothing is, and no other agent takes its place.
    #[cfg(test)]
    Agent(Agent),
}

impl Choice {
    /// What Continue does for these rows with the switch as it stands: the plan of the switch, for the agents the choice names. A switch that is off plans nothing, for any choice.
    pub fn plan(&self, rows: &[Row], switch_on: bool) -> Plan {
        match self {
            Choice::Everyone => plan::plan(rows, switch_on),
            #[cfg(test)]
            Choice::Nobody => Plan::default(),
            #[cfg(test)]
            Choice::Agent(agent) => plan::plan(rows, switch_on).only(&[*agent]),
        }
    }

    /// What Esc puts on this computer: the adapters of the agents that are here, as before the screen asked (b4749, and the switch is taken as on: it is about what is written into the folders
    /// of the agents and this is not), and nothing once the person has chosen or skipped, for that is a person who has said which agent they mean and Esc is the way out of the card.
    pub fn escape_plan(&self, rows: &[Row]) -> Plan {
        match self {
            Choice::Everyone => plan::plan(rows, true),
            #[cfg(test)]
            Choice::Nobody | Choice::Agent(_) => Plan::default(),
        }
    }

    /// The line that `WelcomeView::describe` says of the choice for the tests and scripts that read the card, none while nothing has been asked.
    pub fn line(&self) -> Option<String> {
        match self {
            Choice::Everyone => None,
            #[cfg(test)]
            Choice::Nobody => Some("nobody".to_string()),
            #[cfg(test)]
            Choice::Agent(agent) => Some(agent.title().to_string()),
        }
    }
}

/// What Continue would change for one agent of a plan, with nothing written. Built for the tests until the screen that asks calls it.
#[cfg(all(test, feature = "gui"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Changes {
    pub agent: Agent,
    /// What is put into the agent's folders, and what would fail.
    pub put: PutIn,
    /// Whether the agent is given the note at the start of each session: Continue turns it on in Cursio's own settings when an agent that is set up has it.
    pub note: bool,
    /// The adapter that Continue puts on this computer in the background for the agent, by its card's key.
    pub adapter: Option<&'static str>,
}

/// What Continue would change for this plan: one `Changes` for each agent of it, in its order, found with nothing written. The plan is the one that `Choice::plan` made, which is the one that
/// `write` and the fetch go by, so an agent that is not in it is not in this either, and the entries are what a press would then do.
#[cfg(all(test, feature = "gui"))]
pub(crate) fn changes(plan: &Plan, places: &Places) -> Vec<Changes> {
    plan.gets()
        .iter()
        .map(|gets| Changes {
            agent: gets.agent,
            put: agents_page::would_put_in(places, gets.agent),
            note: gets.note,
            adapter: plan.only(&[gets.agent]).adapters().first().copied(),
        })
        .collect()
}

/// What one press of Continue wrote.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Written {
    /// The agents that this press set up, in the order of the plan.
    pub done: Vec<Agent>,
    /// The agents that it could not set up, each with the lines that the write said (what `agents_page::change` returns).
    pub failed: Vec<(Agent, Vec<String>)>,
}

/// One press of Continue: `put` is asked once, in the order of the plan, for each agent of the plan that is not `done` already, and for no other agent whatever. An agent that failed on an
/// earlier press is asked again (the next Continue "tries those agents again"), one that is done never is, so that a second press cannot write twice. What `put` answers is the lines of
/// what went wrong, none for an agent that was set up.
pub fn write(plan: &Plan, done: &[Agent], mut put: impl FnMut(Agent) -> Vec<String>) -> Written {
    let mut written = Written::default();
    for agent in plan.agents() {
        if done.contains(&agent) {
            continue;
        }
        let lines = put(agent);
        if lines.is_empty() {
            written.done.push(agent);
        } else {
            written.failed.push((agent, lines));
        }
    }
    written
}

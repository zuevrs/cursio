//! Which agent the first run sets up and fetches for: the person's choice, kept by the agent's stable id.
//!
//! The card plans every agent that Continue can write for (`plan::plan`); a `Choice` narrows that plan to one agent or to nobody, and the narrowed plan is the one thing that Continue writes by
//! (`write`), puts the adapters on this computer by (`Plan::adapters`) and ends the card by, so that the agents that were written for and the agents that were fetched for cannot differ.
//!
//! The choice is an `Agent`, never the place of a row: the rows are looked at again and may come in another order, and a late answer of a program changes how an agent stands and not
//! which agent was chosen. A chosen agent that Continue cannot write for (not here, signed out, its program cannot be run) has a plan of nothing: no other agent stands in for it,
//! however ready, and no agent is ever chosen for the person in silence.
//!
//! HOW THE SCREEN CALLS IT. The card of the first run starts at `Nobody` (`WelcomeView::look_for_folders`), so that nothing is written, fetched or started before the person has chosen, and
//! none of it for an agent they did not: a press on a mark calls `WelcomeView::choose(agent)`, by the agent and not by the place of its row, and a press on the mark that is chosen calls
//! `WelcomeView::opt_out()`. The one thing the card does of itself is to choose the agent that is the only one here that can be set up, in sight (the ring on its mark and what Continue would
//! change, said before the press: `WelcomeView::auto_choose`). Esc writes nothing and fetches nothing there. The card that the menu opens again (Set Up Agents) is no first run and asks no
//! one which agent comes first: it keeps `Everyone`, the one switch that plans every agent that Continue can write for, and Esc still puts the adapters of the agents that are here on this
//! computer (b4749), as it did before the first run asked.
//!
//! WHAT IT WOULD CHANGE. Before Continue, the card says what the press will write for the plan as it stands (`changes(plan, places)` here, read by `WelcomeView::refresh_plan`): one `Changes`
//! for each agent of it and none for any other, with the folders it makes, the links of the skill it makes or takes away, the file that gets the hooks with the writer's own dry run of it
//! (`Put`s, in the order they are written), whether the note at the start of a session is given, and the adapter that is fetched. It is read from the plan of the skill and the dry runs of
//! the hooks that the write itself runs (`agents_page::would_put_in`) and writes nothing. Each `Put` says whose folder it is in: all are the chosen agent's own but one, OpenCode's own link
//! of the skill, which goes when Claude Code is chosen (OpenCode reads Claude Code's). What the person is shown is `changes` of the same `choice.plan(rows, switch_on)` that the press writes by.

use super::Agent;
use super::plan::{self, Plan};
use crate::firstrun::Row;
#[cfg(feature = "gui")]
use crate::settings_ui::agents_page::{self, Places, PutIn};

/// Who the first run is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// Nobody has been asked: the one switch of the card decides, and it plans for every agent that Continue can write for, as it always did. This is the card that the menu opens again; Esc
    /// still puts the adapters of the agents that are here on this computer (b4749). The card of the first run starts at `Nobody`.
    #[default]
    Everyone,
    /// Nobody is chosen (the first run before the person has chosen, or after they let go): nothing is written for any agent and nothing is fetched, by Continue or by Esc, and no agent's Thread
    /// is the one that is started.
    Nobody,
    /// The one agent that is chosen, by its stable id: it alone is written for and fetched for, and when it cannot be (yet) nothing is, and no other agent takes its place.
    Agent(Agent),
}

impl Choice {
    /// What Continue does for these rows with the switch as it stands: the plan of the switch, for the agents the choice names. A switch that is off plans nothing, for any choice.
    pub fn plan(&self, rows: &[Row], switch_on: bool) -> Plan {
        match self {
            Choice::Everyone => plan::plan(rows, switch_on),
            Choice::Nobody => Plan::default(),
            Choice::Agent(agent) => plan::plan(rows, switch_on).only(&[*agent]),
        }
    }

    /// What Esc puts on this computer: the adapters of the agents that are here, as before the first run asked (b4749, and the switch is taken as on: it is about what is written into the
    /// folders of the agents and this is not), and nothing once the card asks, for that is a person who is to say which agent they mean and Esc is the way out of the card.
    pub fn escape_plan(&self, rows: &[Row]) -> Plan {
        match self {
            Choice::Everyone => plan::plan(rows, true),
            Choice::Nobody | Choice::Agent(_) => Plan::default(),
        }
    }

    /// The agent that is chosen, if one is.
    pub fn agent(&self) -> Option<Agent> {
        match self {
            Choice::Everyone | Choice::Nobody => None,
            Choice::Agent(agent) => Some(*agent),
        }
    }

    /// The line that `WelcomeView::describe` says of the choice for the tests and scripts that read the card: the agent's name, `nobody` after the person let go, none while nothing has been asked.
    pub fn line(&self) -> Option<String> {
        match self {
            Choice::Everyone => None,
            Choice::Nobody => Some("nobody".to_string()),
            Choice::Agent(agent) => Some(agent.title().to_string()),
        }
    }
}

/// What Continue would change for one agent of a plan, with nothing written.
#[cfg(feature = "gui")]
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
#[cfg(feature = "gui")]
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

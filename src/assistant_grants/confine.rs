//! Whether work that is handed to another agent can be held to what it was given. Until something says it can, it cannot: the answer is no.
//!
//! A Worktree keeps a task's EDITS apart from the folder a person works in, and that is all it does. It is a folder of its own, not a fence: the agent that works in it runs with the person's
//! account and can read, write and run things anywhere the account can, unless the agent itself is held back. What holds an agent back is its own mode (a plan or read only mode asks before it
//! changes anything, and it is the agent that enforces it), chosen when its Thread is begun. So a task is handed over only where two things are both so: the folder it begins in is the project's
//! (or the Worktree made for it), and the agent can be begun in a mode that holds it to what the task was allowed. A card that says nothing about its agent's modes, an agent that has no approval step
//! at all, and a build that has not been told how its starter begins Threads, all give no guarantee, and no guarantee is no handing over.
//!
//! What this does not promise is said in the words of the preview too: the agent is held by its own mode, Cursio does not put it in a sandbox of its own, and the agent's own tools (the ones the
//! person set up for it) are not added to or taken away from.

use crate::assistant_tasks::record::Access;
use crate::vendors::power::{Level, ModePower};

/// What is known of holding an agent to an access.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// It can be held, and this is how, in the words that a preview says it in.
    Yes { how: String },
    /// It cannot be held, or nobody can say that it can: the words say what is missing.
    No { why: String },
}

impl Held {
    /// Whether it can be held.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn is_held(&self) -> bool {
        matches!(self, Held::Yes { .. })
    }
}

/// Whoever begins the Threads of handed-over tasks, and so is the only one who knows whether an agent is held to `access` when it is begun. The tasks only ask: a starter that begins an agent in the
/// mode that `Cards::mode_for` names says `Held::Yes` for it, and one that does not says nothing, which is no.
pub trait Confinement: Sync {
    /// Whether a Thread of `agent`, begun for a task with `access`, is held to it.
    fn hold(&self, agent: &str, access: Access) -> Held;
}

/// The confinement that is in place until a real one is: nothing is held, so nothing is handed over.
#[derive(Clone, Copy, Debug, Default)]
#[cfg(any(test, not(feature = "gui")))]
pub struct Unconfined;

#[cfg(any(test, not(feature = "gui")))]
impl Confinement for Unconfined {
    fn hold(&self, _agent: &str, _access: Access) -> Held {
        Held::No { why: "nothing has said yet that a task handed to another agent is held to its project and its tools, so none is handed over".to_string() }
    }
}

/// What the agents' own cards know of the modes that hold them. A starter that begins a Thread for a task in the mode `mode_for` names answers `Confinement::hold` with `Cards::hold`; the preview
/// then promises what the start does, because both are read from the same row of the card.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cards;

/// Whether a mode is the kind that says what it is for: plan and read only modes stop an agent from changing anything, while the others only ask before each change.
fn plan_like(row: &ModePower) -> bool {
    let text = format!("{} {}", row.id, row.name).to_ascii_lowercase();
    text.contains("plan") || text.contains("read")
}

impl Cards {
    /// The mode of the agent's own to begin a Thread in so that it is held to `access`, or why none is known. A task that only reads begins in a plan or read only mode where the agent has one, or
    /// else in a mode where every change asks; one that changes files begins in the mode where files change and commands ask, or else in one where everything asks. An agent whose card says nothing
    /// of its modes, one that has no approval step at all and one that is only known by its own screen is held to nothing.
    pub fn mode_for(agent: &str, access: Access) -> Result<&'static ModePower, String> {
        let Some(id) = crate::vendors::by_key(agent) else {
            return Err(format!("Cursio has no card for the agent `{agent}`, so it cannot say how that agent is held"));
        };
        let card = id.spec();
        let table = &card.power;
        if !table.is_known() {
            return Err(format!("the card of {} says nothing of what it does without asking", card.display_name));
        }
        if table.floor == Level::Full {
            return Err(format!("{} has no approval step at all, so a task given to it cannot be held to {}", card.display_name, access.words()));
        }
        let rows = || table.mode_power.iter().filter(|row| !table.is_terminal_only(row.id) && !table.floor.above(row.level));
        let found = match access {
            Access::Read => rows().filter(|row| row.level == Level::Safe).min_by_key(|row| !plan_like(row)),
            Access::Edit => rows().find(|row| row.level == Level::Edits).or_else(|| rows().find(|row| row.level == Level::Safe)),
        };
        found.ok_or_else(|| format!("no mode of {} is known that holds a task to {}", card.display_name, access.words()))
    }
}

impl Confinement for Cards {
    fn hold(&self, agent: &str, access: Access) -> Held {
        match Cards::mode_for(agent, access) {
            Ok(mode) => {
                let what = match mode.level {
                    Level::Edits => "files change without asking and commands ask first",
                    _ => "the agent asks the person before it changes anything",
                };
                Held::Yes { how: format!("it begins in its {} mode, where {what}; the agent holds itself to that, and Cursio does not put it in a sandbox of its own", mode.name) }
            }
            Err(why) => Held::No { why },
        }
    }
}

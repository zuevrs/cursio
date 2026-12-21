//! Whether new work fits one Computer, as a reason when it does not. Pure: the same facts give the same word, and nothing here reads a clock, a disk or a connection.
//!
//! The reasons are asked in the order of how much waiting could do about them, the ones that nothing but a person changes first (not allowed, not the same project, not the same commit,
//! no such agent, not the same account) and capacity last, so that a Computer that is full AND has another commit is said to have another commit: waiting for room there would not help.

use super::facts::{AgentFacts, FRESH, Facts, Need, Project, Seen};
use serde::{Deserialize, Serialize};

/// One Computer that the person allowed new work to go to (`[[orchestration.computer]]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allowance {
    /// The name of the Computer (`[[machine]] name`).
    pub name: String,
    /// How many workers of Managers may be there at once, as Cursio keeps count. 0 is not allowed at all.
    pub workers: u32,
    /// The project folders on that Computer that work may be sent to, each the folder of a clone: Cursio looks in these and nowhere else.
    pub folders: Vec<String>,
}

/// Where the work would go.
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    /// This Computer, where the Manager is: the project is its own folder, the account is its own, and the model is judged by the start itself.
    Here,
    /// A Computer that the person allowed.
    There(&'a Allowance),
}

/// What `judge` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// It fits. `folder` is where the work is to start there: the listed folder that holds the same project at the same commit (none for this Computer).
    Fits { folder: Option<String> },
    /// It does not, and why.
    Not(Why),
}

impl Verdict {
    /// Whether it fits. Only the tests ask it this way: the code matches on the two words.
    #[cfg(test)]
    pub fn fits(&self) -> bool {
        matches!(self, Verdict::Fits { .. })
    }
}

/// Why new work is not sent to a Computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Why {
    /// The person has not allowed new work there, or has taken it back.
    NotAllowed,
    /// It could not be reached.
    Offline { said: String },
    /// What it said is older than a decision trusts.
    Stale { seconds: u64 },
    /// It did not say this (`what`: its capacity, its folders or its agent). Not saying is not room.
    Unsaid { what: String },
    /// The work has no git project to match, so no other Computer can be shown to hold the same.
    NoProject,
    /// The person listed no project folder for it.
    NoFolderListed,
    /// None of the folders listed for it holds this project. `named` is a folder of the same name that holds another one.
    ProjectMissing { named: Option<String> },
    /// The folder holds the project at another commit.
    Revision { folder: String, there: String, here: String },
    /// Files in the folder there differ from the commit it stands at.
    DirtyThere { folder: String },
    /// Files here differ from the commit: another Computer, shown the commit, would not see what the Manager sees.
    DirtyHere,
    /// The agent is not installed there.
    NoAgent { agent: String },
    /// The agent uses another account there than here (`None` is the agent's own login).
    Account { here: Option<String>, there: Option<String> },
    /// The account it uses there has nothing left for now.
    Spent,
    /// The model is not one it offers.
    NoModel { model: String },
    /// As many workers are there as the person allowed.
    OwnerFull { ours: u32, workers: u32 },
    /// As many Threads work there as it lets work at once.
    HostFull { working: u32, limit: u32 },
    /// The Manager has as many workers at work as the person lets one Manager have.
    ManagerFull { at_work: u32, cap: u32 },
    /// It has no list of the models of this agent on this account that a Thread of its own said lately (nothing here starts an agent to ask), so it cannot be shown to offer the one that the work asks for.
    /// Waiting does not change that: only a Thread there that says them does.
    ModelUnlisted { model: String },
}

impl Why {
    /// Whether this can pass without anyone changing a setting or a folder: the Computer comes back, answers, has room again, or its account is refilled. What cannot is a reason to refuse
    /// the work at once, when every Computer has one, and not to keep it waiting for ever.
    pub fn may_pass(&self) -> bool {
        matches!(
            self,
            Why::Offline { .. } | Why::Stale { .. } | Why::Unsaid { .. } | Why::Spent | Why::OwnerFull { .. } | Why::HostFull { .. } | Why::ManagerFull { .. }
        )
    }
}

/// Whether `need` fits the Computer `target`, as it said of itself in `facts`, when `ours` workers of Cursio's own are already counted there, at the time `now`.
pub fn judge(target: Target<'_>, facts: &Facts, need: &Need, ours: u32, now: u64) -> Verdict {
    if let Target::There(allowance) = target
        && allowance.workers == 0
    {
        return Verdict::Not(Why::NotAllowed);
    }
    if let Some(said) = &facts.down {
        return Verdict::Not(Why::Offline { said: said.clone() });
    }
    let age = now.saturating_sub(facts.at);
    if age > FRESH {
        return Verdict::Not(Why::Stale { seconds: age });
    }
    let folder = match target {
        Target::Here => None,
        Target::There(allowance) => match place_of(allowance, facts, need) {
            Ok(folder) => Some(folder),
            Err(why) => return Verdict::Not(why),
        },
    };
    // The agent is judged as it is in the folder that was chosen, which is where the worker begins and so where its account, its limit and its models are: never as it is in another folder.
    let agent = match &folder {
        // A program that is not installed is not installed in every folder, whichever of them said so.
        Some(path) => facts.agent_in(path).or(facts.agent.as_ref().filter(|said| !said.found)),
        None => facts.agent.as_ref(),
    };
    if let Some(path) = &folder
        && agent.is_none()
        && facts.agent.is_some()
    {
        return Verdict::Not(Why::Unsaid { what: format!("which account the agent uses in {path}") });
    }
    if let Some(why) = agent_trouble(target, agent, need) {
        return Verdict::Not(why);
    }
    if let Some(why) = capacity_trouble(target, facts, ours) {
        return Verdict::Not(why);
    }
    Verdict::Fits { folder }
}

/// The folder of the Computer that holds the project of `need` at the commit that `need` is at, or why there is none.
fn place_of(allowance: &Allowance, facts: &Facts, need: &Need) -> Result<String, Why> {
    let Some(project) = &need.project else {
        return Err(Why::NoProject);
    };
    if project.dirty {
        return Err(Why::DirtyHere);
    }
    if allowance.folders.is_empty() {
        return Err(Why::NoFolderListed);
    }
    let mut unsaid = false;
    let mut same_name = None;
    let mut mismatch: Option<Why> = None;
    for path in &allowance.folders {
        match facts.folder(path) {
            None | Some(Seen::Unreadable { .. }) => unsaid = true,
            Some(Seen::Missing | Seen::NotRepo) => {}
            Some(Seen::Repo { first, head, dirty }) => {
                if *first != project.first {
                    if same_name.is_none() && named_like(path, project) {
                        same_name = Some(path.clone());
                    }
                } else if *head != project.head {
                    mismatch.get_or_insert(Why::Revision { folder: path.clone(), there: head.clone(), here: project.head.clone() });
                } else if *dirty {
                    mismatch.get_or_insert(Why::DirtyThere { folder: path.clone() });
                } else {
                    return Ok(path.clone());
                }
            }
        }
    }
    Err(match mismatch {
        Some(why) => why,
        None if unsaid => Why::Unsaid { what: "its project folders".to_string() },
        None => Why::ProjectMissing { named: same_name },
    })
}

/// Whether the last part of `path` is the name of `project`.
fn named_like(path: &str, project: &Project) -> bool {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().is_some_and(|last| !last.is_empty() && last == project.name)
}

/// What is wrong with the agent there, if anything.
fn agent_trouble(target: Target<'_>, agent: Option<&AgentFacts>, need: &Need) -> Option<Why> {
    let Some(agent) = agent else {
        return Some(Why::Unsaid { what: format!("whether {} is installed", need.agent) });
    };
    if !agent.found {
        return Some(Why::NoAgent { agent: need.agent.clone() });
    }
    if let Target::Here = target {
        return None;
    }
    if agent.account != need.account {
        return Some(Why::Account { here: need.account.clone(), there: agent.account.clone() });
    }
    if agent.spent {
        return Some(Why::Spent);
    }
    let model = need.model.as_ref()?;
    match &agent.models {
        None => Some(Why::ModelUnlisted { model: model.clone() }),
        Some(models) if models.iter().any(|offered| offered == model) => None,
        Some(_) => Some(Why::NoModel { model: model.clone() }),
    }
}

/// What is wrong with the room there, if anything: the workers that Cursio keeps there against what the person allowed, and the Threads at work there against what it lets work.
fn capacity_trouble(target: Target<'_>, facts: &Facts, ours: u32) -> Option<Why> {
    if let Target::There(allowance) = target
        && ours >= allowance.workers
    {
        return Some(Why::OwnerFull { ours, workers: allowance.workers });
    }
    let (Some(working), Some(limit)) = (facts.working, facts.limit) else {
        return Some(Why::Unsaid { what: "how many Threads are at work".to_string() });
    };
    (limit > 0 && working >= limit).then_some(Why::HostFull { working, limit })
}

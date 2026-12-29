//! What a Computer says of itself when it is asked whether new work could go there, and what the new work asks of it: the two sides that `judge` holds against each other.
//!
//! A Computer is never taken to be free for want of an answer. A field that it did not say is `None`, a Computer that could not be reached says why it could not be, and `judge` turns
//! every one of those into a reason not to send work there, never into room.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// How old what a Computer said may be, in seconds, before a decision asks again.
pub const FRESH: u64 = 20;

/// What a Computer said when it was asked (`far::Question::Fit` for the folders, the agent and the Threads at work; its session server for the panes), as the asker holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    /// When it was said, in seconds since 1970. The asker puts its own clock here: a far Cursio does not know the time of the one that asks.
    pub at: u64,
    /// Why it could not be reached; none when it could.
    pub down: Option<String>,
    /// How many Threads are at work there now; none when it did not say.
    pub working: Option<u32>,
    /// The most Threads it lets work at once (`max_working_threads`, which is 0 where none is set); none when it did not say.
    pub limit: Option<u32>,
    /// The project folders that it was asked about, each as it found it.
    pub folders: Vec<Folder>,
    /// The agent it was asked about; none when it did not say.
    pub agent: Option<AgentFacts>,
    /// How the panes that Cursio started there stand, as `(pane, how)`; none when it did not say. A pane that is not in the list is gone.
    pub panes: Option<Vec<(u32, Standing)>>,
    /// The run of the session server that listed the panes (`Welcome::server_id`): a pane number means one pane only within one run of its server. None where it did not say, and so where the link is
    /// not confirmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<u64>,
    /// The panes that it was asked about, as they stand, for what a Manager is told of its workers there (`relay`); none when it did not say how its panes stand. A pane that is not in the list is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workers: Option<Vec<Worker>>,
    /// The agent as it is in each folder that holds a project, as `(folder, agent)`: a folder may have an account of its own, and so its own account, whether that is spent, and models. `agent` above
    /// is the agent in the first of those folders, which is all that an older Cursio says (`Facts::agent_in`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agent_in_folders: Vec<(String, AgentFacts)>,
}

impl Facts {
    /// What it said of the agent as it is in the folder `path`, where the work would begin. An older Cursio says the agent only as it is in the first folder that holds a project, so what `agent` says is
    /// taken for that folder alone: for any folder after it, the account, the limit and the models are not known, and the first folder's are never lent to it.
    pub fn agent_in(&self, path: &str) -> Option<&AgentFacts> {
        if let Some((_, agent)) = self.agent_in_folders.iter().find(|(folder, _)| folder == path) {
            return Some(agent);
        }
        let first = self.folders.iter().find(|folder| matches!(folder.seen, Seen::Repo { .. }))?;
        if first.path == path { self.agent.as_ref() } else { None }
    }

    /// What is known of a Computer that could not be reached: that, and nothing else.
    pub fn down(why: impl Into<String>, at: u64) -> Facts {
        Facts { at, down: Some(why.into()), ..Facts::default() }
    }

    /// The same facts, said at `at` in the clock of the one that asked.
    pub fn said_at(mut self, at: u64) -> Facts {
        self.at = at;
        self
    }

    /// What it said of the folder `path`, if it was asked about it and said.
    pub fn folder(&self, path: &str) -> Option<&Seen> {
        self.folders.iter().find(|folder| folder.path == path).map(|folder| &folder.seen)
    }

    /// How the pane `pane` stands there: none where it is gone, or where the Computer did not say how its panes stand (`None` inside: the question is not answered).
    pub fn standing_of(&self, pane: u32) -> Option<Option<Standing>> {
        self.panes.as_ref().map(|panes| panes.iter().find(|(number, _)| *number == pane).map(|(_, how)| *how))
    }
}

/// The agent as each folder that holds a project has it, and as the first of them has it: `said` is asked for the agent in a folder (none: in no folder). That first one is what an older Cursio reads as
/// the agent of the Computer (`Facts::agent_in`); a folder that holds no project has none of its own.
pub fn agents_by_folder(folders: &[Folder], said: &dyn Fn(Option<&Path>) -> AgentFacts) -> (AgentFacts, Vec<(String, AgentFacts)>) {
    let by_folder: Vec<(String, AgentFacts)> = folders
        .iter()
        .filter(|folder| matches!(folder.seen, Seen::Repo { .. }))
        .map(|folder| (folder.path.clone(), said(Some(Path::new(&folder.path)))))
        .collect();
    let first = match by_folder.first() {
        Some((_, agent)) => agent.clone(),
        None => said(None),
    };
    (first, by_folder)
}

/// One project folder as the Computer found it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    /// The folder, as the person listed it.
    pub path: String,
    pub seen: Seen,
}

/// What a project folder turned out to be.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Seen {
    /// A git folder: the commit that its history begins with (which no other project has, whatever it is called), the commit it stands at, and whether files in it differ from that commit.
    Repo { first: String, head: String, dirty: bool },
    /// There is no such folder.
    Missing,
    /// It is there and is no git folder.
    NotRepo,
    /// It could not be looked at.
    Unreadable { why: String },
}

/// What a Computer says of one agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentFacts {
    /// Whether the program is installed there.
    pub found: bool,
    /// The account it uses there, by its name; none: the agent's own login, which has no name.
    pub account: Option<String>,
    /// Whether that account has nothing left for now.
    pub spent: bool,
    /// The models it offers there, as a Thread of that Computer said them lately for the account named above (`models_said`); none when the Computer cannot say.
    pub models: Option<Vec<String>>,
}

/// How a pane that Cursio started stands, as its Computer says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Its agent is starting, working or waiting for the person: it takes a place.
    AtWork,
    /// It is still open and its agent is done or has failed: it takes none.
    Over,
}

/// What an agent in a pane says it is doing, as far as its Manager is told of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doing {
    /// At work: nothing is wanted of anyone.
    Working,
    /// Stopped for an answer or for a permission.
    Asking,
    /// Has done what it was asked, and is ready for the next thing.
    Finished,
    /// Stopped because something went wrong.
    Failed,
}

/// One pane that Cursio started on a Computer, as that Computer's session server lists it: what a Manager that follows its worker there is told from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worker {
    pub pane: u32,
    /// The process of the pane's program. Another pane that comes to have this number after the server was started again has another process.
    pub pid: u32,
    /// What its agent says it is doing; none while it has said nothing.
    pub doing: Option<Doing>,
    /// How many times the agent told its server how it stands (`PaneStatus::serial`): a second end is news too.
    pub serial: u64,
    /// What it asks, or what it did, in one line with secrets taken out.
    pub said: Option<String>,
    /// The code its program ended with; none while it runs.
    pub ended: Option<i32>,
}

/// What the new work asks of a Computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Need {
    /// The agent that is to run, by the name of its program (`claude`, `omp`).
    pub agent: String,
    /// The model it is to run on, when the Manager chose one.
    pub model: Option<String>,
    /// The account that the Manager's own agent uses here, by its name; none: the agent's own login. The worker is to use the same one.
    pub account: Option<String>,
    /// The project it is to work in; none when its folder is no git folder, which no other Computer can be shown to hold.
    pub project: Option<Project>,
}

/// The project of the new work, as this Computer has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// What the folder is called.
    pub name: String,
    /// The commit that the history begins with: what tells one project from another that has the same name.
    pub first: String,
    /// The commit it stands at.
    pub head: String,
    /// Whether files here differ from that commit.
    pub dirty: bool,
}

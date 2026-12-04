//! How Cursio hears one agent, said once. The head of an agent's page (`Cursio cannot hear it yet`), the dot of its row, the line `Hooks and skill` and the line of its status all read this and
//! nothing else, so that they cannot say two things about one fact. They did: each read only the person's own settings file, and an agent whose hooks stood in the settings file of the
//! project (or in its local one) was said to be unheard in the head while the line beside it said that a pane of the agent had just been heard.
//!
//! An agent that reads three settings files (Claude Code's: the person's own, the project's and the project's local one) runs every hook that stands in any of them. The person's own file is what
//! `Set up` writes, so it is asked first, and it alone decides while it has Cursio's hooks. The other two are read here, from the places that the agent's card names for its hooks, and are never written.

use std::path::Path;

use serde_json::Value;

use crate::vendors::VendorSpec;
use crate::vendors::customize::{Base, HookShape, Shape};
use crate::welcome::Standing;

/// Through which file Cursio's hooks reach it from an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hearing {
    /// The person's own settings have them: every project is heard.
    User,
    /// The settings file of the project has them (and the person's own have none): the agent is heard in this project only.
    Project,
    /// The local settings file of the project has them (and no other does): this project only, and the person's alone.
    Local,
    /// None of the three has a hook of Cursio's.
    Not,
}

impl Hearing {
    /// Whether the hooks stand in a file of the project and not in the person's own: the one case that the person's own file does not say.
    pub fn is_beside(self) -> bool {
        matches!(self, Hearing::Project | Hearing::Local)
    }
}

/// Which of the project's two settings files have a hook of Cursio's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beside {
    pub project: bool,
    pub local: bool,
}

/// Whether the hooks that stand in the person's own settings reach Cursio: a whole set, some of them, the extension of an older Cursio, or an agent that tells Cursio by itself. What is in and
/// not trusted yet (Codex) is silent, and a file that cannot be read says nothing.
fn heard_by(user: &Standing) -> bool {
    matches!(user, Standing::Done | Standing::Itself | Standing::Some(..) | Standing::Old)
}

/// How an agent is heard, from how the person's own settings stand and which of the project's files have its hooks: the person's own first, then the project's, then the local one.
pub fn hearing(user: &Standing, beside: Beside) -> Hearing {
    if heard_by(user) {
        Hearing::User
    } else if beside.project {
        Hearing::Project
    } else if beside.local {
        Hearing::Local
    } else {
        Hearing::Not
    }
}

/// How an agent is heard where the project is `project`, asking the files only where the person's own settings leave the question open: nothing is read for an agent whose own file has the hooks,
/// or has none and cannot be touched (a fault stays the fault of that file), or where there is no project.
pub fn through(card: &VendorSpec, user: &Standing, project: Option<&Path>) -> Hearing {
    match project {
        Some(project) if *user == Standing::Open => hearing(user, beside(card, project)),
        _ => hearing(user, Beside::default()),
    }
}

/// The standing of the hooks as the page says it: where the person's own settings have none and the hooks are heard through a file of the project, they are in place, and every line that says
/// how the agent stands says so. Anything else stays as the person's own file says it.
pub fn standing(user: Standing, hearing: Hearing) -> Standing {
    match (user, hearing) {
        (Standing::Open, Hearing::Project | Hearing::Local) => Standing::Done,
        (user, _) => user,
    }
}

/// Which of the project's settings files hold a hook of Cursio's for this agent: the card names the files it reads hooks from (`customize.hooks`), and those that lie in a project are asked. A file
/// that is not there, cannot be read or is no JSON has none.
pub fn beside(card: &VendorSpec, project: &Path) -> Beside {
    let mut found = Beside::default();
    let Some(place) = card.customize.hooks.place() else { return found };
    for spot in place.spots {
        let (Base::Project, Shape::HookEvents(shape)) = (spot.base, spot.shape) else { continue };
        if !holds_ours(&crate::os_paths::below(project, spot.path), shape, card.key) {
            continue;
        }
        if is_local(spot.path) {
            found.local = true;
        } else {
            found.project = true;
        }
    }
    found
}

/// Whether a card's place is the local file of a project (`.claude/settings.local.json`): the agents that have one name it so.
fn is_local(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|name| name.contains(".local."))
}

/// Whether the hooks file at `file` has a hook of Cursio's, in the shape that the agent lists the programs of an event in.
fn holds_ours(file: &Path, shape: HookShape, agent: &str) -> bool {
    let Ok(Some(text)) = crate::install::read_for_status(file) else { return false };
    let Ok(root) = serde_json::from_str::<Value>(&text) else { return false };
    let Some(events) = root.get("hooks").and_then(Value::as_object) else { return false };
    let ours = |hook: &Value| crate::install::is_ours(hook, agent);
    events.values().filter_map(Value::as_array).flatten().any(|entry| match shape {
        HookShape::Flat => ours(entry),
        HookShape::Nested => entry.get("hooks").and_then(Value::as_array).is_some_and(|hooks| hooks.iter().any(ours)),
    })
}

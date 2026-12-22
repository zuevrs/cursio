//! The words of what work that is handed to another agent may be allowed, and nothing wider.
//!
//! A grant or a rule can only say things that are spelled here. There is no word for merging, publishing or pushing, for answering the task's own permission questions, for another account or for
//! another Project, so none can be allowed by accident, by a default or by a rule that is widened later: a thing that has no word cannot be put in a file or compared against one. What a person
//! sees in a preview is made of the same words, so what is shown is what is bound.

use crate::assistant_tasks::record::{Access, Origin};
use serde::{Deserialize, Serialize};

/// One thing that a handed-over task may be allowed to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Read the project's files and answer. Nothing changes.
    Read,
    /// Change files in a Worktree of its own, which a person reviews. Never in the folder the person works in.
    EditInWorktree,
}

impl Action {
    /// Every action there is, in the order that a list says them.
    pub const ALL: [Action; 2] = [Action::Read, Action::EditInWorktree];

    fn bit(self) -> u8 {
        match self {
            Action::Read => 1,
            Action::EditInWorktree => 2,
        }
    }

    /// The action as a person reads it.
    pub fn words(self) -> &'static str {
        match self {
            Action::Read => "read the project's files and answer",
            Action::EditInWorktree => "change files in a Worktree of its own",
        }
    }
}

/// A set of actions: the most that a grant or a rule allows, or all that a request needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "Vec<Action>", into = "Vec<Action>")]
pub struct Actions(u8);

impl From<Vec<Action>> for Actions {
    fn from(list: Vec<Action>) -> Actions {
        Actions(list.iter().fold(0, |bits, one| bits | one.bit()))
    }
}

impl From<Actions> for Vec<Action> {
    fn from(set: Actions) -> Vec<Action> {
        set.list()
    }
}

impl Actions {
    /// What a task with this access needs: a task that changes files reads them too.
    pub fn of(access: Access) -> Actions {
        match access {
            Access::Read => Actions(Action::Read.bit()),
            Access::Edit => Actions(Action::Read.bit() | Action::EditInWorktree.bit()),
        }
    }

    /// Whether everything in `other` is allowed by this.
    pub fn covers(self, other: Actions) -> bool {
        other.0 & !self.0 == 0
    }

    /// The actions in it, in the order of `Action::ALL`.
    pub fn list(self) -> Vec<Action> {
        Action::ALL.into_iter().filter(|one| self.0 & one.bit() != 0).collect()
    }

    /// The actions as a person reads them, one after the other.
    pub fn words(self) -> String {
        let list: Vec<&str> = self.list().into_iter().map(Action::words).collect();
        if list.is_empty() { "nothing".to_string() } else { list.join(", then ") }
    }
}

/// What kind of material goes along with a task, from the least to the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    /// Only what the assistant says the task is.
    Words,
    /// And passages that it picked out of its Thread or the project's files.
    Excerpts,
    /// And files of the project that the task is told to read.
    Files,
    /// And decisions that the assistant kept and that a person chose to hand over with this one task. It is the most, so no rule that was made from anything less covers it, and none is made from it:
    /// what the assistant decided goes along only where a person was shown it for this very task.
    Decisions,
}

impl Material {
    pub fn words(self) -> &'static str {
        match self {
            Material::Words => "only the assistant's own words",
            Material::Excerpts => "its own words and passages it picked out",
            Material::Files => "its own words, passages and files of the project to read",
            Material::Decisions => "its own words, passages, files of the project to read and decisions that a person chose to hand over",
        }
    }
}

/// The kind of handing over: who asks for it, which is what a standing rule is about besides who does the work and where.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Class {
    /// A person asked, or an assistant on a person's turn.
    Asked,
    /// The runs of one Automation, with nobody at the screen when they hand work out.
    Automation { automation: String },
}

impl Class {
    /// The class of what made a task: a scheduled run is its Automation's, not that run's.
    pub fn of(origin: &Origin) -> Class {
        match origin {
            Origin::OnDemand => Class::Asked,
            Origin::Scheduled { automation, .. } => Class::Automation { automation: automation.clone() },
        }
    }

    #[cfg(any(test, not(feature = "gui")))]
    pub fn words(&self) -> String {
        match self {
            Class::Asked => "when it is asked for".to_string(),
            Class::Automation { automation } => format!("when the Automation {automation} runs"),
        }
    }
}

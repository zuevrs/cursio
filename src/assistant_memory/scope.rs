//! Which assistant and which Project a decision may be about, asked of the assistants as they are NOW.
//!
//! A decision is kept under the id of the assistant it was approved for and the id of the Project it is about (the Computer and the real place of its folder, so that two Projects with one name
//! on one Computer, or one folder on two, are never one). It may be made only for an assistant that is in use and is allowed in that Project, and it is given to work only while that is still true:
//! a Project that is taken back leaves the decisions where they are, out of reach, for the person to read, correct or remove.

use super::Fault;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::snapshot::Snapshot;

/// The assistant and the Project that a change to the decisions is for. It cannot be made but by `check`, so a change that has one was for an assistant that was in use and allowed in the
/// Project when it was looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    assistant: AssistantId,
    project: ProjectId,
}

impl Anchor {
    /// The anchor of `assistant` in `project`, or why there is none.
    pub fn check(assistants: &Snapshot, assistant: &AssistantId, project: &ProjectId) -> Result<Anchor, Fault> {
        match standing(assistants, assistant, project) {
            Standing::Live => Ok(Anchor { assistant: assistant.clone(), project: project.clone() }),
            other => Err(Fault::Scope(other.words())),
        }
    }

    pub fn assistant(&self) -> &AssistantId {
        &self.assistant
    }

    pub fn project(&self) -> &ProjectId {
        &self.project
    }
}

/// Whether what an assistant remembers in a Project can be reached now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The assistant is in use and allowed in the Project.
    Live,
    /// No assistant has this id: it was let go of.
    AssistantGone,
    /// The assistant is put away: what it remembers is kept as it is and is given to nothing until it is brought back.
    PutAway,
    /// The Project was taken back from the assistant.
    ProjectTakenBack,
}

impl Standing {
    pub fn words(self) -> &'static str {
        match self {
            Standing::Live => "the assistant may use what it remembers here",
            Standing::AssistantGone => "there is no such assistant: it may have been let go of",
            Standing::PutAway => "the assistant is put away: bring it back first",
            Standing::ProjectTakenBack => "the assistant is not allowed in that Project",
        }
    }
}

/// How the assistant `assistant` stands with the Project `project` in this read of the assistants.
pub fn standing(assistants: &Snapshot, assistant: &AssistantId, project: &ProjectId) -> Standing {
    let Some(one) = assistants.get(assistant) else { return Standing::AssistantGone };
    if !one.is_active() {
        return Standing::PutAway;
    }
    if one.scope.project().is_some_and(|owned| owned != project) {
        return Standing::ProjectTakenBack;
    }
    if !one.allowed.iter().any(|allowed| &allowed.project == project) {
        return Standing::ProjectTakenBack;
    }
    Standing::Live
}

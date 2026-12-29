//! What the tests of the grants make again and again: a project folder of their own, and the facts a preview is made from. No agent is started, no account is read and no network is asked.

use super::packet::{Basics, Content, Passage, Preview};
use crate::assistant_tasks::record::{Access, Executor};
use crate::assistants::id::{AssistantId, ProjectId};
use std::path::PathBuf;

/// A folder of the project, real (links followed), with `src` and a file in it, and the facts around it.
pub(super) struct Setup {
    pub folder: PathBuf,
    pub owner: AssistantId,
    pub executor: Executor,
    pub project: ProjectId,
}

impl Setup {
    pub fn new(tag: &str) -> Setup {
        let top = crate::testkit::scratch::fresh(&format!("assistant-grants-{tag}"));
        let folder = crate::os_fs::canonical(&top).unwrap().join("project");
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("src/lib.rs"), "pub fn parse() {}\n").unwrap();
        let folder = crate::os_fs::canonical(&folder).unwrap();
        let project = ProjectId::of("", &folder);
        Setup { folder, owner: someone(), executor: Executor { agent: "codex".into(), model: Some("gpt-test".into()) }, project }
    }

    pub fn basics(&self, access: Access) -> Basics<'_> {
        Basics {
            recipient: &self.owner,
            recipient_name: "Reviewer",
            executor: &self.executor,
            agent_name: "Codex",
            host: "",
            account: "work",
            project: &self.project,
            folder: &self.folder,
            access,
            held: "it begins in its read only mode",
            isolation: "it works where the project is and changes nothing",
        }
    }

    /// The preview of a plain read-only task: one sentence, nothing along with it.
    pub fn preview(&self) -> Preview {
        Preview::build(&self.basics(Access::Read), &words_only("Check the parser", "Read src/parser and say whether the error handling is complete.")).unwrap()
    }

    pub fn make(&self, relative: &str, text: &str) {
        let at = self.folder.join(relative);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
}

/// The assistant that the pure tests make their previews for.
pub(super) fn someone() -> AssistantId {
    AssistantId::parse(&format!("asst-{:032x}", 1)).unwrap()
}

/// A task that is only words.
pub(super) fn words_only<'a>(title: &'a str, statement: &'a str) -> Content<'a> {
    Content { title, statement, passages: &[], files: &[] }
}

/// A task with passages and files.
pub(super) fn with<'a>(statement: &'a str, passages: &'a [Passage<'a>], files: &'a [&'a str]) -> Content<'a> {
    Content { title: "Check the parser", statement, passages, files }
}

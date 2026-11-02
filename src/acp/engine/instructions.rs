//! The files that tell an agent what to do (`AGENTS.md`, `CLAUDE.md`, ...) are read by the agent when a session begins and not again
//! (`fix172` t5). This is the file before it says anything: the engine has the places for it and nothing is told.

use super::*;

/// What is kept of the files at a session's start, for the note that says one changed.
#[derive(Default)]
pub(in crate::acp) struct Watch;

impl Watch {
    pub(in crate::acp) fn begin(&mut self, _folder: &Path, _card: Option<&crate::vendors::VendorSpec>) {}

    pub(in crate::acp) fn is_on(&self) -> bool {
        false
    }

    pub(in crate::acp) fn changed(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// The note that says what changed.
pub(in crate::acp) fn instruction_words(_names: &[String]) -> String {
    String::new()
}

impl Engine {
    /// A session began, or the agent was begun again.
    pub(super) fn instructions_begin(&mut self) {
        let card = self.vendor();
        let folder = self.opts.cwd.clone();
        self.instructions.begin(&folder, card);
    }

    /// A turn begins.
    pub(super) fn instructions_look(&mut self, _out: &mut Vec<Out>) {}
}

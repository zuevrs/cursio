//! A single replacement, never a search by pane number or provider session.
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Origin {
    pub account: u64,
    pub declared: Option<String>,
    pub agent: String,
    pub folder: PathBuf,
    pub command: String,
    pub owner: Option<String>,
}

pub(in crate::workspace) struct ResumeDraft {
    origin: Origin,
    field: crate::scrollsave::ChatDraft,
}

impl ResumeDraft {
    pub(super) fn new(origin: Origin, field: crate::scrollsave::ChatDraft) -> Self {
        Self { origin, field }
    }

    pub(super) fn into_field(self, destination: Option<Origin>) -> Option<crate::scrollsave::ChatDraft> {
        self.origin.accepts(&destination?).then_some(self.field)
    }
}

impl Origin {
    pub(super) fn accepts(&self, next: &Self) -> bool {
        !self.agent.is_empty() && !self.command.is_empty() && self.folder.is_absolute() && self == next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_launch_and_owner_can_receive_the_field() {
        let origin = || Origin {
            account: 1, declared: None, agent: "codex".into(), folder: std::env::temp_dir(), command: "same adapter".into(), owner: Some("a:p".into()),
        };
        let old = origin();
        assert!(old.accepts(&origin()));
        for owner in [None, Some("b:p".into()), Some("a:q".into())] {
            assert!(!old.accepts(&Origin { owner, ..origin() }));
        }
        assert!(!old.accepts(&Origin { declared: Some("other".into()), ..origin() }));
        assert!(!old.accepts(&Origin { account: 2, ..origin() }));
        assert!(!old.accepts(&Origin { agent: "claude".into(), ..origin() }));
        assert!(!old.accepts(&Origin { command: "different profile".into(), ..origin() }));
        assert!(!old.accepts(&Origin { folder: old.folder.join("other"), ..origin() }));
    }
}

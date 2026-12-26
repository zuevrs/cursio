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
    // Only a Thread with no saved session may start under a new number.
    target: Option<String>,
    field: crate::scrollsave::ChatDraft,
}

impl ResumeDraft {
    pub(super) fn new(origin: Origin, target: Option<&str>, field: crate::scrollsave::ChatDraft) -> Self {
        Self { origin, target: target.map(str::to_owned), field }
    }

    pub(super) fn into_field(self, destination: Option<Origin>, session: Option<&str>) -> Option<crate::scrollsave::ChatDraft> {
        let actual = session.filter(|id| !id.trim().is_empty())?;
        if self.target.as_deref().is_some_and(|expected| expected != actual) {
            return None;
        }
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

    #[test]
    fn a_replacement_in_the_same_folder_can_still_be_another_conversation() {
        let origin = || Origin {
            account: 8, declared: Some(String::new()), agent: "adapter".into(),
            folder: std::env::temp_dir(), command: "launch".into(), owner: None,
        };
        let saved = |target| ResumeDraft::new(origin(), target, crate::scrollsave::ChatDraft {
            text: "  Δ\r\n\n  continuation\n".into(), files: vec!["local image.png".into()], ..Default::default()
        });
        for session in [None, Some(""), Some(" "), Some("sibling")] {
            assert!(saved(Some("original")).into_field(Some(origin()), session).is_none());
        }
        assert!(saved(None).into_field(None, Some("fresh")).is_none());
        let field = saved(Some("original")).into_field(Some(origin()), Some("original")).unwrap();
        assert_eq!(field.text, "  Δ\r\n\n  continuation\n");
        assert_eq!(field.files, ["local image.png"]);
        assert!(saved(None).into_field(Some(origin()), Some("fresh")).is_some());
    }
}

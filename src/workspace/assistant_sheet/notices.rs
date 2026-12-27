//! The settings page applies a switch immediately. The sheet owns a draft
//! until its revision has been accepted, and writes only switches it changed.
use crate::assistant_notifications::{self as prefs, Kind};
use crate::notify::assistant_rows::Choices;

#[derive(Clone, Copy)]
pub(super) struct Draft {
    initial: Choices,
    pub(super) current: Choices,
}

impl Draft {
    pub(super) fn load(id: &str) -> Self {
        let initial = Choices::load(id);
        Self { initial, current: initial }
    }

    fn changes(mut self) -> impl Iterator<Item = (Option<Kind>, bool)> {
        [None, Some(Kind::Approval), Some(Kind::Completed), Some(Kind::Failed)]
            .into_iter()
            .filter_map(move |kind| {
                let on = *self.current.setting(kind);
                (on != *self.initial.setting(kind)).then_some((kind, on))
            })
    }

    pub(super) fn changed(self) -> bool {
        self.changes().next().is_some()
    }

    pub(super) fn save(self, id: &str) -> Result<(), String> {
        for (kind, on) in self.changes() {
            match kind {
                None => prefs::set_muted(id, on)?,
                Some(kind) => prefs::set_enabled(id, kind, on)?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discarding_or_reverting_a_switch_leaves_no_pending_change() {
        let original = Draft::load("");
        let mut draft = original;
        for kind in [Some(Kind::Completed), None, Some(Kind::Failed), Some(Kind::Approval)] {
            let value = draft.current.setting(kind);
            *value = !*value;
            assert_eq!(draft.changes().collect::<Vec<_>>(), [(kind, *draft.current.setting(kind))]);
            assert!(!original.changed());
            *draft.current.setting(kind) = *draft.initial.setting(kind);
            assert!(!draft.changed());
        }
    }
}

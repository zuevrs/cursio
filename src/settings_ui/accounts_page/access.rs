//! A project menu can outlive the project or profile that opened it.
use std::path::Path;

pub(in crate::settings_ui) fn project_choice<'a>(
    shown: &Path,
    current: Option<&Path>,
    choices: &'a [String],
    index: usize,
) -> Result<Option<&'a str>, ()> {
    if current != Some(shown) {
        return Err(());
    }
    match index {
        0 => Ok(None),
        at => choices.get(at - 1).map(|name| Some(name.as_str())).ok_or(()),
    }
}

/// Rotation is read asynchronously. Only use its predictions while the selection still agrees.
pub(in crate::settings_ui) fn prediction_current<'a>(
    live: impl Iterator<Item = &'a str>,
    snapshot: impl Iterator<Item = &'a str>,
) -> bool {
    live.eq(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lost_project_never_retargets_or_clears_another_project() {
        let root = Path::new("/a");
        let choices = ["one".to_owned(), "two".to_owned()];
        for current in [None, Some(Path::new("/b"))] {
            for at in 0..=2 {
                assert!(project_choice(root, current, &choices, at).is_err());
            }
        }
        assert_eq!(project_choice(root, Some(root), &choices, 2), Ok(Some("two")));
        assert!(project_choice(root, Some(root), &choices[..1], 2).is_err());
        assert_eq!(project_choice(root, Some(root), &choices[..1], 0), Ok(None));
    }

    #[test]
    fn rotation_waits_for_the_matching_read_after_a_switch_or_return_to_default() {
        let first = ["one"];
        let second = ["two"];
        assert!(!prediction_current(first.into_iter(), second.into_iter()));
        assert!(!prediction_current([].into_iter(), first.into_iter()));
        assert!(prediction_current(second.into_iter(), second.into_iter()));
        assert!(prediction_current([].into_iter(), [].into_iter()));
    }
}

/// Resolve a delayed press against the open card and the live profile folders.
pub(super) fn target<'a, T: Eq>(card: Option<T>, vendor: T, folder: &Path, mut live: impl Iterator<Item = &'a Path>) -> bool {
    card == Some(vendor) && live.any(|candidate| candidate == folder)
}

#[test]
fn retry_requires_the_same_assistant_and_folder_every_time() {
    let team = Path::new("/claude/team");
    let other = Path::new("/codex/team");
    for _ in 0..2 {
        assert!(!target(None, 1, team, [team].into_iter()));
        assert!(!target(Some(2), 1, team, [team].into_iter()));
        assert!(!target(Some(1), 1, team, [other].into_iter()));
        assert!(!target(Some(1), 1, team, [].into_iter()));
        assert!(target(Some(1), 1, team, [other, team].into_iter()));
    }
}

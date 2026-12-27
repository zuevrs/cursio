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

/// A return from the login tab belongs to one folder. Resolve the catalogue id
/// again because the card can change while the tab is open.
pub(super) fn refresh_id<'a, 'b, T: Eq + Copy>(
    card: Option<T>,
    vendor: T,
    folder: &Path,
    live: impl Iterator<Item = &'a Path>,
    entries: impl Iterator<Item = (T, &'b str)>,
) -> Option<&'b str> {
    if !target(card, vendor, folder, live) {
        return None;
    }
    let mut matching = entries.filter(|(of, _)| *of == vendor);
    let (_, id) = matching.next()?;
    matching.next().is_none().then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_can_retry_after_a_missing_entry_without_checking_a_neighbour() {
        let folder = Path::new("/test/one");
        let check = |card, entries: &[(u8, &'static str)]| {
            refresh_id(card, 1, folder, [folder].into_iter(), entries.iter().copied())
        };
        let both = [(2, "other"), (1, "selected")];
        assert_eq!(check(Some(1), &both[..1]), None);
        assert_eq!(check(Some(2), &both), None);
        assert_eq!(check(None, &both), None);
        for duplicate in [[(1, "first"), (1, "second")], [(1, "second"), (1, "first")]] {
            assert_eq!(check(Some(1), &duplicate), None);
        }
        for _ in 0..2 {
            assert_eq!(check(Some(1), &both), Some("selected"));
        }
    }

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

/// A return from another window only ends the reminder for that account.
pub(super) fn finish<T: Eq, V>(
    pending: &mut std::collections::HashMap<std::path::PathBuf, (T, V)>,
    product: T,
    folder: &Path,
) -> bool {
    if !pending.get(folder).is_some_and(|(owner, _)| *owner == product) {
        return false;
    }
    pending.remove(folder);
    true
}

#[test]
fn cancel_retry_and_late_refresh_leave_other_accounts_pending() {
    let team = Path::new("/claude/team");
    let work = Path::new("/claude/work");
    let other = Path::new("/codex/team");
    let mut pending = std::collections::HashMap::from([(work.to_owned(), (1, true)), (other.to_owned(), (2, false))]);
    for _ in 0..2 {
        pending.insert(team.to_owned(), (1, true));
        assert!(!finish(&mut pending, 2, team));
        assert!(finish(&mut pending, 1, team));
        assert!(!finish(&mut pending, 1, team));
        assert_eq!(pending.len(), 2);
    }
    assert!(finish(&mut pending, 2, other));
    assert!(pending.contains_key(work));
}

/// The default for new Threads can change while an older Thread is waiting.
pub(super) fn origin<T: Eq>(source: Option<&(T, String)>, vendor: T, profile: &str) -> bool {
    source.is_some_and(|(agent, name)| *agent == vendor && !name.is_empty() && name == profile)
}

#[test]
fn the_original_profile_is_scoped_to_its_assistant() {
    let source = (1, "team".to_owned());
    assert!(origin(Some(&source), 1, "team"));
    assert!(!origin(Some(&source), 2, "team"));
    assert!(!origin(Some(&source), 1, "work"));
    assert!(!origin(None, 1, "team"));
    assert!(!origin(Some(&(1, String::new())), 1, ""));
}

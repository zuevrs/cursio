//! Match destinations immediately. A menu owns only its latest background read.
mod content;
mod menu;
pub(super) use menu::listen;

use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Default)]
struct Flight(Option<Arc<AtomicBool>>);

impl Flight {
    fn cancel(&mut self) {
        if let Some(old) = self.0.take() { old.store(true, Ordering::Release) }
    }

    fn start(&mut self) -> Arc<AtomicBool> {
        self.cancel();
        let stop = Arc::new(AtomicBool::new(false));
        self.0 = Some(stop.clone());
        stop
    }
}

/// Names can be shared by bots in different Projects.
pub(super) fn in_scope(scope: Option<&super::AssistantId>, owner: &super::AssistantId) -> bool {
    scope.is_none_or(|id| id == owner)
}

pub(super) fn index(fields: &[&str]) -> String {
    fields.join("\n").to_lowercase()
}

pub(super) fn matches(index: &str, words: &[&str]) -> bool {
    words.iter().all(|word| index.contains(word))
}

/// A pending, foreign or duplicate pane blocks the saved row until the
/// conflict clears. Picking the first matching pane depends on hash order.
pub(super) fn local_holder<T>(mut claims: impl Iterator<Item = (T, bool)>) -> Result<Option<T>, ()> {
    match claims.next() {
        None => Ok(None),
        Some((pane, true)) if claims.next().is_none() => Ok(Some(pane)),
        _ => Err(()),
    }
}

/// A live holder wins over the pane left behind by a reconnect. Only
/// use a stopped pane when its ownership is unique and still matches.
pub(super) fn display_holder<T>(claims: impl Iterator<Item = (T, bool, bool)>) -> Result<Option<T>, ()> {
    let mut stopped = None;
    let mut conflict = false;
    let live = local_holder(claims.filter_map(|(id, matches, running)| {
        if running { return Some((id, matches)) }
        if !matches || stopped.replace(id).is_some() { conflict = true }
        None
    }))?;
    if live.is_some() { return Ok(live) }
    if conflict { return Err(()) }
    Ok(stopped)
}

pub(super) fn can_edit<T: Eq>(display: Option<(T, bool)>, running: Result<Option<T>, ()>) -> bool {
    let expected = display.and_then(|(pane, live)| live.then_some(pane));
    running == Ok(expected)
}

// Manual names live outside the assistant revision. A second edit while
// the palette is open must not silently replace the newer name.
pub(super) fn edit_state(ticket: &str, name: Option<&str>) -> String {
    format!("{ticket}\t{}", name.unwrap_or_default())
}

/// A stale row cannot fall back to another conversation of the same assistant.
pub(super) fn current<T>(seen: u64, revision: Option<u64>, target: Option<&T>, eligible: impl FnOnce(&T) -> bool) -> bool {
    revision == Some(seen) && target.is_none_or(eligible)
}

/// The first answer may supply a binding while the list is open. The pane
/// must still belong to the same assistant in the same Project.
pub(super) fn same_place<A: Eq, P: Eq>(owner: &A, project: &P, now: &A, folder: &P) -> bool {
    owner == now && project == folder
}

/// A focused page takes precedence over visit order. Otherwise use the most
/// recently visited binding with an unambiguous pane, never hash-map order.
pub(super) fn home_host<'a, T: Copy + Eq, A: Eq, P: Eq, B: Eq + 'a>(
    owner: &A, project: &P, focused: Option<T>,
    hosts: impl Iterator<Item = (T, A, P, Option<B>)>, recent: impl Iterator<Item = &'a B>,
) -> Option<T> {
    let mut available = Vec::new();
    for (pane, assistant, folder, binding) in hosts {
        if !same_place(owner, project, &assistant, &folder) { continue }
        if Some(pane) == focused { return Some(pane) }
        if let Some(key) = binding { available.push((key, pane)) }
    }
    if available.is_empty() { return None }
    for key in recent {
        let claims = available.iter().filter(|(binding, _)| binding == key).map(|(_, pane)| (*pane, true));
        if let Ok(Some(pane)) = local_holder(claims) {
            return Some(pane);
        }
    }
    None
}

/// The palette outlives its row. Match the session as well as the slot, since
/// a retry can attach a conversation while a prompt has the keyboard.
pub(super) fn ticket(owner: &str, revision: u64, binding: &str, generation: u64, session: &str, archived: bool) -> Option<String> {
    if [owner, binding, session].iter().any(|field| field.is_empty() || field.contains(char::is_control)) {
        return None;
    }
    Some(format!("{owner}\t{revision}\t{binding}\t{generation}\t{session}\t{archived}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_follows_the_verified_child_and_recovers_after_ambiguous_restore() {
        let choose = |focused, panes: &[(u32, &str, &str, Option<u64>)]| {
            home_host(&"north", &"field", focused, panes.iter().copied(), [83, 42].iter())
        };
        let foreign = (9, "south", "field", Some(83));
        let moved = (7, "north", "island", Some(83));
        let child = (4, "north", "field", Some(42));
        let main = (3, "north", "field", Some(83));
        assert_eq!(choose(Some(9), &[foreign, moved]), None);
        assert_eq!(choose(Some(7), &[foreign, moved, child]), Some(4));
        assert_eq!(choose(None, &[child, (8, "north", "field", Some(42))]), None);
        assert_eq!(choose(None, &[child]), Some(4));
        assert_eq!(choose(None, &[child, main]), Some(3));
        assert_eq!(choose(Some(4), &[main, child]), Some(4));
        assert_eq!(choose(None, &[(6, "north", "field", None)]), None);
    }

    #[test]
    fn metadata_edits_follow_reconnects_and_reject_foreign_windows() {
        let stopped = ((21, false), true, false);
        let resumed = ((34, true), true, true);
        let local = display_holder([stopped].into_iter()).unwrap();
        assert!(can_edit(local, Ok(None)));
        assert!(!can_edit(local, Ok(Some(34))));
        assert!(!can_edit(local, Err(())));
        let restored = display_holder([stopped, resumed].into_iter()).unwrap();
        assert!(can_edit(restored, Ok(Some(34))));
        assert!(!can_edit(restored, Ok(Some(21))));
        assert!(!can_edit(restored, Ok(None)));
        assert!(can_edit(None::<(u32, bool)>, Ok(None)));
    }

    #[test]
    fn rename_after_a_sibling_edit_requires_the_original_manual_name() {
        let saved = ticket("north", 17, "leaf", 9, "session", false).unwrap();
        let blank = edit_state(&saved, None);
        let renamed = edit_state(&saved, Some("Δ\twest"));
        assert_ne!(blank, renamed);
        assert_ne!(renamed, edit_state(&saved, Some("Δ")));
        assert_eq!(renamed, edit_state(&saved, Some("Δ\twest")));
    }

    #[test]
    fn stopped_thread_stays_nested_until_replaced_by_a_live_holder() {
        let stopped = (4, true, false);
        assert_eq!(display_holder([stopped].into_iter()), Ok(Some(4)));
        for current in [(8, true, true), (8, false, true), (8, true, false), (8, false, false)] {
            let expected = if current.1 && current.2 { Ok(Some(8)) } else { Err(()) };
            assert_eq!(display_holder([stopped, current].into_iter()), expected);
            assert_eq!(display_holder([current, stopped].into_iter()), expected);
        }
        assert_eq!(display_holder([(4, false, false)].into_iter()), Err(()));
        assert_eq!(display_holder(std::iter::empty::<(i32, bool, bool)>()), Ok(None));
    }

    #[test]
    fn ambiguous_live_rows_recover_only_after_the_conflict_clears() {
        for mut claims in [vec![(11, true), (47, false)], vec![(11, true), (47, true)]] {
            for _ in 0..2 {
                assert_eq!(local_holder(claims.iter().copied()), Err(()));
                claims.reverse();
            }
            claims.pop();
            assert_eq!(local_holder(claims.into_iter()), Ok(Some(11)));
        }
        assert_eq!(local_holder([(17, false)].into_iter()), Err(()));
        assert_eq!(local_holder(std::iter::empty::<(u32, bool)>()), Ok(None));
    }

    #[test]
    fn pending_selection_never_follows_a_reassigned_pane() {
        assert!(same_place(&1, &2, &1, &2));
        assert!(!same_place(&1, &2, &1, &3));
        assert!(!same_place(&1, &2, &3, &2));
    }

    #[test]
    fn combine_owner_role_project_and_title_in_any_order() {
        let row = index(&["Éva", "Review changes", "Garden", "Test roses"]);
        assert!(matches(&row, &["ros", "éva", "gard", "review"]));
        assert!(matches(&row, &[]));
        assert!(!matches(&row, &["ros", "orchard"]));
    }

    #[test]
    fn same_title_in_two_projects_stays_scoped() {
        let rows = ["Garden", "Library"].map(|project| index(&["Ada", project, "Review"]));
        assert_eq!(rows.iter().filter(|row| matches(row, &["review"])).count(), 2);
        assert_eq!(rows.iter().position(|row| matches(row, &["review", "lib"])), Some(1));
    }

    #[test]
    fn recheck_the_exact_target_even_if_the_assistant_is_unchanged() {
        let eligible = |id: &u64| *id == 7;
        assert!(current(3, Some(3), Some(&7), eligible));
        assert!(!current(3, Some(3), Some(&8), eligible));
        assert!(!current(3, Some(4), Some(&7), eligible));
        assert!(!current(3, None, None, eligible));
    }
}

#[cfg(test)]
#[test]
fn retry_and_archive_invalidate_a_pending_edit() {
    let first = ticket("a", 1, "b", 3, "s", false).unwrap();
    for other in [
        ticket("a", 1, "b", 3, "s", true),
        ticket("a", 1, "b", 3, "t", false),
        ticket("a", 1, "b", 4, "s", false),
        ticket("a", 2, "b", 3, "s", false),
        ticket("a", 1, "c", 3, "s", false),
        ticket("x", 1, "b", 3, "s", false),
    ] {
        assert_ne!(other.as_deref(), Some(first.as_str()));
    }
    assert!(ticket("a", 1, "b", 3, "x\ty", false).is_none());
}

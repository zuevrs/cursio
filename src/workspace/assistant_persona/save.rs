//! Loaded under assistants so the same private rules validator and revision guard as the full sheet apply.
#[cfg(test)]
use super::id::AssistantId;
use super::{Fault, lifecycle::Edit, names, store::Store};

pub(crate) fn preview(role: &str, rules: &str) -> Result<(String, String), Fault> {
    Ok((names::line(role, "role", true)?, names::conversation_rules(rules)?))
}

#[cfg(test)]
pub(crate) fn save(store: &Store, id: &AssistantId, seen: u64, role: String, rules: &str) -> Result<u64, Fault> {
    let snapshot = store.read();
    let one = snapshot.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
    if seen != one.revision {
        return Err(Fault::Stale { revision: one.revision });
    }
    commit(store, one, role, rules)
}

pub(crate) fn same_owner(before: &super::record::Assistant, current: &super::record::Assistant) -> bool {
    before.id == current.id && before.made == current.made && before.host == current.host && before.scope == current.scope
        && before.restored_revision == current.restored_revision
}

// A restored or manually edited record can reuse a revision. Compare the
// fields shown when opening the editor inside the same transaction as the write.
pub(crate) fn commit(
    store: &Store, original: &super::record::Assistant, role: String, rules: &str,
) -> Result<u64, Fault> {
    let (role, rules) = preview(&role, rules)?;
    let id = &original.id;
    store.change(|snapshot, now| {
        let one = snapshot.open_for_change(id, original.revision)?;
        if original != &*one {
            return Err(Fault::Stale { revision: one.revision });
        }
        if one.conversation_rules != rules {
            one.conversation_rules = rules;
            one.revision += 1;
            one.changed = now;
        }
        let revision = one.revision;
        snapshot.edit(id, Edit { role: Some(role), ..Edit::default() }, revision, now)?;
        snapshot.get(id).map(|one| one.revision).ok_or_else(|| Fault::Unknown(id.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::fixtures::{personal, place, store_at};

    #[test]
    fn retry_cannot_retarget_another_owner_or_computer() {
        let store = store_at(&place("persona-owner"));
        let id = store.create(personal("Sable")).unwrap();
        let other = store.create(personal("Kite")).unwrap();
        let snapshot = store.read();
        let one = snapshot.get(&id).unwrap();
        let mut changed = one.clone();
        assert!(same_owner(one, &changed));
        assert!(!same_owner(one, snapshot.get(&other).unwrap()));
        changed.scope = crate::assistants::fixtures::of_project("Marten", "/atlas").scope;
        assert!(!same_owner(one, &changed));
        changed.clone_from(one);
        changed.host.push_str("elsewhere");
        assert!(!same_owner(one, &changed));
        changed.clone_from(one);
        changed.made = one.made.wrapping_add(1);
        assert!(!same_owner(one, &changed));
    }

    #[test]
    fn restoring_an_archived_assistant_requires_reopening_before_retry() {
        let store = store_at(&place("persona-archive"));
        let id = store.create(personal("Cedar")).unwrap();
        let initial = store.read();
        let opened = initial.get(&id).unwrap();
        store.archive(&id, opened.revision).unwrap();
        let archived = store.read();
        store.restore(&id, archived.get(&id).unwrap().revision, None).unwrap();
        let current = store.read();
        let restored = current.get(&id).unwrap();
        assert!(!same_owner(opened, restored));
        assert!(matches!(commit(&store, opened, String::new(), "pending"), Err(Fault::Stale { .. })));
        assert_eq!(store.read().get(&id), Some(restored));
        commit(&store, restored, String::new(), "new draft").unwrap();
        assert_eq!(store.read().get(&id).unwrap().conversation_rules, "new draft");
    }

    #[test]
    fn restored_record_with_the_same_revision_needs_another_review() {
        let store = store_at(&place("persona-manual"));
        let id = store.create(personal("Owl")).unwrap();
        let initial = store.read();
        let one = initial.get(&id).unwrap();
        store.change(|snapshot, _| {
            snapshot.open_for_change(&id, one.revision)?.conversation_rules = "Keep the appendix".into();
            Ok(())
        }).unwrap();
        let result = commit(&store, one, "Reader".into(), "");
        assert!(matches!(result, Err(Fault::Stale { .. })));
        let reopened = store.read();
        let latest = reopened.get(&id).unwrap();
        assert_eq!(latest.conversation_rules, "Keep the appendix");
        commit(&store, latest, "Reader".into(), &latest.conversation_rules).unwrap();
        let saved = store.read();
        assert_eq!(saved.get(&id).unwrap().conversation_rules, latest.conversation_rules);
    }

    #[test]
    fn reopen_and_revert_both_fields_only_at_the_committed_revision() {
        let path = place("persona-reopen");
        let store = store_at(&path);
        let id = store.create(personal("Oriole")).unwrap();
        let initial = store.read();
        let before = initial.get(&id).unwrap();
        let saved = save(&store, &id, before.revision, "  Cartographer ".into(), "  Mark uncertain routes ").unwrap();
        let reopened = store_at(&path);
        let snapshot = reopened.read();
        let one = snapshot.get(&id).unwrap();
        assert_eq!(one.revision, saved);
        assert_eq!(one.role, "Cartographer");
        assert_eq!(one.conversation_rules, "Mark uncertain routes");
        let revert = || save(&reopened, &id, saved, before.role.clone(), &before.conversation_rules);
        let restored = revert().unwrap();
        let again = store_at(&path).read();
        let profile = again.get(&id).unwrap();
        assert_eq!(profile.role, before.role);
        assert_eq!(profile.conversation_rules, before.conversation_rules);
        assert_eq!(profile.revision, restored);
        assert!(matches!(revert(), Err(Fault::Stale { .. })));
        assert_eq!(store.read().revision(), again.revision());
    }

    #[test]
    fn only_the_selected_assistant_changes_and_stale_or_invalid_edits_write_nothing() {
        let store = store_at(&place("persona"));
        let id = store.create(personal("Finch")).unwrap();
        let other = store.create(personal("Jay")).unwrap();
        let before = store.read();
        let revision = before.get(&id).unwrap().revision;
        save(&store, &id, revision, "Editor".into(), "Ask first").unwrap();
        let after = store.read();
        assert_eq!(after.get(&other), before.get(&other));
        let one = after.get(&id).unwrap();
        let mut expected = before.get(&id).unwrap().clone();
        expected.role = "Editor".into();
        expected.conversation_rules = "Ask first".into();
        expected.revision = one.revision;
        expected.changed = one.changed;
        assert_eq!(one, &expected);
        assert!(matches!(save(&store, &id, revision, String::new(), ""), Err(Fault::Stale { .. })));
        assert!(save(&store, &id, one.revision, "two\nlines".into(), "").is_err());
        assert!(save(&store, &id, one.revision, String::new(), "a\nb").is_err());
        assert_eq!(store.read().revision(), after.revision());
        save(&store, &id, one.revision, one.role.clone(), "").unwrap();
        let cleared = store.read();
        let updated = cleared.get(&id).unwrap();
        assert!(updated.conversation_rules.is_empty());
        assert!(updated.revision > one.revision);
        assert_eq!(updated.role, one.role);
    }
}

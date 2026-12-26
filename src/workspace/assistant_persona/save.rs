//! Loaded under assistants so the same private rules validator and revision guard as the full sheet apply.
use super::{Fault, id::AssistantId, lifecycle::Edit, names, store::Store};

pub(crate) fn preview(role: &str, rules: &str) -> Result<(String, String), Fault> {
    Ok((names::line(role, "role", true)?, names::conversation_rules(rules)?))
}

pub(crate) fn save(store: &Store, id: &AssistantId, seen: u64, role: String, rules: &str) -> Result<u64, Fault> {
    let (role, rules) = preview(&role, rules)?;
    store.change(|snapshot, now| {
        let one = snapshot.open_for_change(id, seen)?;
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

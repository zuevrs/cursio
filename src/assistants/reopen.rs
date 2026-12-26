//! Only a deliberate visit to a saved Thread may undo a close.
use super::agent::Part;
use super::binding::{Binding, Ended};
use super::id::AssistantId;
use super::snapshot::Snapshot;
use super::store::Store;
use super::Fault;
use std::path::Path;

pub(crate) fn eligible(snapshot: &Snapshot, id: &AssistantId, binding: &Binding) -> bool {
    let Some(owner) = snapshot.get(id).filter(|one| one.is_active()) else { return false };
    let Some(session) = binding.conversation.as_deref() else { return false };
    if session.trim().is_empty() || session.trim() != session || binding.part != Part::Talks
        || !binding.who.host.is_empty() || !binding.who.account.is_empty()
        || owner.talks.agent != binding.who.agent
        || binding.retired.is_some_and(|end| end.why != Ended::Closed)
        || !owner.allowed.iter().any(|place| place.project == binding.project
            && owner.check_use("", Path::new(&place.root)).is_ok_and(|clear| clear.project == binding.project))
    {
        return false;
    }
    // A second claim can outlive a close. Never choose between owners by row order.
    let mut claims = snapshot.all().iter().flat_map(|one| {
        one.bindings.iter().filter(move |tie| {
            // Different providers can issue the same session id. While both are live the
            // claim is ambiguous. A retired foreign id cannot displace the sole live
            // recipient, but never let it reopen over that recipient either.
            tie.id == binding.id || (tie.conversation.as_deref() == Some(session)
                && (binding.retired.is_some() || tie.is_active() || tie.who.agent == binding.who.agent))
        })
            .map(move |tie| (&one.id, tie))
    });
    claims.next() == Some((id, binding)) && claims.next().is_none()
}

/// Commit only after the pane has been found or the resume command accepted.
/// Recheck under the file lock so a concurrent close or edit wins.
pub(crate) fn visit(store: &Store, revision: u64, id: &AssistantId, binding: &Binding) -> Result<(), Fault> {
    store.change(|snapshot, _| {
        let missing = || Fault::NoBinding(binding.id.clone());
        if snapshot.revision() != revision || !eligible(snapshot, id, binding) {
            return Err(missing());
        }
        let owner = snapshot.assistants.iter_mut().find(|one| &one.id == id).ok_or_else(missing)?;
        let index = owner.bindings.iter().position(|tie| tie == binding).ok_or_else(missing)?;
        let mut recent = owner.bindings.remove(index);
        recent.retired = None;
        owner.bindings.push(recent);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::binding::{Identity, Retired};
    use crate::assistants::fixtures::{personal, place, store_at};

    #[test]
    fn explicit_visit_survives_reload_and_rejects_stale_and_revoked_rows() {
        let path = place("rejoin");
        let store = store_at(&path);
        let id = store.create(personal("Ada")).unwrap();
        let root = path.parent().unwrap().join("work");
        std::fs::create_dir_all(&root).unwrap();
        let seen = || store.read().get(&id).unwrap().revision;
        let project = store.allow_folder(&id, seen(), &root).unwrap().project;
        let who = Identity { agent: "claude".into(), ..Identity::default() };
        let key = store.bind(&id, Part::Talks, &project, &who).unwrap();
        store.attach_conversation(&id, &key, "older").unwrap();
        store.close_binding(&id, &key).unwrap();
        let current = store.bind(&id, Part::Talks, &project, &who).unwrap();
        store.attach_conversation(&id, &current, "current").unwrap();
        let before = store.read();
        let closed = &before.get(&id).unwrap().bindings[0];
        assert!(eligible(&before, &id, closed));
        assert!(before.sole_holder_of("older").is_none());
        store.rename(&id, "Vera", seen()).unwrap();
        assert!(visit(&store, before.revision(), &id, closed).is_err());
        let fresh = store.read();
        visit(&store, fresh.revision(), &id, closed).unwrap();
        let reload = store_at(&path).read();
        let (owner, active) = reload.sole_holder_of("older").unwrap();
        assert_eq!(owner.id, id);
        assert_eq!(active.id, key);
        assert_eq!(owner.bindings.last(), Some(active));
        assert_eq!(reload.sole_holder_of("current").unwrap().1.id, current);
        visit(&store, reload.revision(), &id, active).unwrap();
        let mut duplicate = reload.clone();
        duplicate.assistants[0].bindings[0].conversation = Some("older".into());
        assert!(!eligible(&duplicate, &id, active));
        let mut foreign = duplicate;
        foreign.assistants[0].bindings[0].who.agent = "codex".into();
        assert!(!eligible(&foreign, &id, active));
        foreign.assistants[0].bindings[0].retired = Some(Retired { at: 20, why: Ended::Closed });
        assert!(eligible(&foreign, &id, active));
        foreign.assistants[0].bindings[0].who.agent = active.who.agent.clone();
        assert!(!eligible(&foreign, &id, active));
        for why in [Ended::AgentChanged, Ended::AccountGone, Ended::Replaced, Ended::ProjectTakenBack] {
            let mut denied = reload.clone();
            let row = denied.assistants[0].bindings.last_mut().unwrap();
            row.retired = Some(Retired { at: 20, why });
            let row = row.clone();
            assert!(!eligible(&denied, &id, &row));
        }
        store.close_binding(&id, &key).unwrap();
        store.revoke_project(&id, seen(), &project).unwrap();
        store.allow_folder(&id, seen(), &root).unwrap();
        let after = store.read();
        assert!(!eligible(&after, &id, after.get(&id).unwrap().bindings.last().unwrap()));
    }
}

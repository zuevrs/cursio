//! Only a deliberate visit to a saved Thread may undo a close.
use super::agent::Part;
use super::binding::{Binding, Ended};
use super::id::AssistantId;
use super::snapshot::Snapshot;
use super::store::Store;
use super::Fault;
use std::path::Path;

/// A provider may announce its session after the composer was made. Recover
/// only the storage key, never permission to resume, send or delegate. Provider
/// collisions remain ambiguous for actions that only have a session id.
pub(crate) fn draft_owner<'a>(snapshot: &'a Snapshot, session: &str, agent: &str, folder: &Path)
    -> Option<(&'a AssistantId, &'a super::id::ProjectId)>
{
    if !super::binding::valid_session(session) || agent.is_empty() || !super::opening::readable(snapshot) {
        return None;
    }
    // Count before filtering by access. A revoked or archived claim cannot
    // become evidence for the other assistant in the same folder.
    let mut claims = snapshot.all().iter().flat_map(|one| {
        one.bindings.iter().filter(move |tie| tie.who.host.is_empty() && tie.who.agent == agent
            && tie.conversation.as_deref() == Some(session)).map(move |tie| (one, tie))
    });
    let (one, tie) = claims.next()?;
    if claims.next().is_some() || !tie.is_active() || tie.part != Part::Talks || !tie.who.account.is_empty()
        || one.talks.agent != agent || one.check_use("", folder).ok()?.project != tie.project
    {
        return None;
    }
    Some((&one.id, &tie.project))
}

pub(crate) fn eligible(snapshot: &Snapshot, id: &AssistantId, binding: &Binding) -> bool {
    let Some(owner) = snapshot.get(id).filter(|one| one.is_active()) else { return false };
    let Some(session) = binding.conversation.as_deref() else { return false };
    if !super::binding::valid_session(session) || !super::opening::readable(snapshot) || binding.part != Part::Talks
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
    fn late_sessions_after_restart_restore_only_their_own_draft() {
        use crate::assistants::opening::{remember, save_session};
        let path = place("late-sessions");
        let store = store_at(&path);
        let root = path.parent().unwrap().join("shared");
        std::fs::create_dir_all(&root).unwrap();
        let who = Identity { agent: "claude".into(), ..Identity::default() };
        let make = |name, session| {
            let id = store.create(personal(name)).unwrap();
            store.allow_folder(&id, 1, &root).unwrap();
            let clear = store.clear(&id, "", &root).unwrap();
            let main = remember(&store, &id, &clear, &who, session).unwrap();
            (id, clear, main)
        };
        let (ada, a, first) = make("Ada", "a-main");
        let (bo, b, second) = make("Bo", "b-main");
        let child = save_session(&store, &bo, &b, &who, "b-more", Some(&second)).unwrap();
        store.rename(&ada, "Vera", store.read().get(&ada).unwrap().revision).unwrap();
        assert!(save_session(&store, &ada, &a, &who, "b-more", Some(&first)).is_err());
        save_session(&store, &ada, &a, &who, "a-more", Some(&first)).unwrap();
        assert_eq!(save_session(&store, &bo, &b, &who, "b-more", Some(&second)).unwrap(), child);
        let mut after = store_at(&path).read();
        for _ in 0..2 {
            after.assistants.reverse();
            for one in &mut after.assistants {
                one.bindings.reverse();
            }
            for (session, owner) in [("b-more", &bo), ("a-main", &ada), ("a-more", &ada), ("b-main", &bo)] {
                assert_eq!(draft_owner(&after, session, "claude", &root), Some((owner, &a.project)));
                assert!(draft_owner(&after, session, "codex", &root).is_none());
                assert!(draft_owner(&after, session, "claude", path.parent().unwrap()).is_none());
            }
        }
        let mut clash = after.clone();
        clash.assistants[1].bindings[0].conversation = Some("a-main".into());
        clash.assistants[1].archived = Some(1);
        assert!(draft_owner(&clash, "a-main", "claude", &root).is_none());
        assert_eq!(draft_owner(&after, "a-main", "claude", &root), Some((&ada, &a.project)));
    }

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

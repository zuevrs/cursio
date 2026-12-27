//! Exercise the real guarded launch, then rewind only the task write.
//! The grant has survived and the new window has no live launch cache.

use super::rig::{Agents, Rig, Wants, commit_repo, say_yes, thread_of, work};
use crate::assistant_tasks::dispatch::Dispatcher;
use crate::assistant_tasks::{file, phase::Phase};
use crate::assistant_tasks::record::{Access, Start};

#[test]
fn the_guard_receipt_bridges_a_lost_task_write_for_reads_and_edits() {
    for access in [Access::Read, Access::Edit] {
        let rig = Rig::new(if access == Access::Read { "receipt-read" } else { "receipt-edit" });
        if access == Access::Edit && !commit_repo(&rig.world.root) {
            continue;
        }
        let door = rig.door("predecessor");
        let offer = Wants { access, ..Wants::read(&rig, "inspect") }.offer(&rig, &door).unwrap();
        say_yes(&rig, &door, &offer).unwrap();
        let id = &offer.operation;
        let mut pending = work(&rig, id);
        let native = thread_of(door.start(id, &rig.here()));
        let written = work(&rig, id);
        pending.place = written.place.clone();
        pending.tree = written.tree;
        pending.attempt = written.attempt;
        pending.start = Some(Start {
            attempt: pending.attempt, key: rig.agents.seen()[0].key.clone(), run: "predecessor".into(), at: pending.changed,
        });
        let stores = &rig.world;
        // Restore the pre-acknowledgement state with the exact original checkout.
        let path = file::place_in(&stores.top.join("tasks"));
        let doc = file::load(&path).doc;
        assert_eq!(doc.operations.len(), 1);
        let save = |op: &crate::assistant_tasks::record::Operation| {
            let mut copy = doc.clone();
            copy.operations = vec![serde_json::to_value(op).unwrap()];
            file::save(&path, &copy).unwrap();
        };
        let empty = Agents::new();
        let restart = Dispatcher::new(&stores.tasks, &stores.people, &empty, &empty, "next");
        let mut stale = pending.clone();
        stale.start.as_mut().unwrap().run.push_str("-other");
        save(&stale);
        assert!(restart.restore_with_grants(&stores.grants).unwrap().adopted.is_empty());
        assert_eq!(work(&rig, id).phase, Phase::Uncertain);
        assert!(work(&rig, id).child.is_none());

        let mut foreign = pending.clone();
        foreign.owner = crate::assistants::id::AssistantId::fresh(|one| one == &pending.owner).unwrap();
        save(&foreign);
        assert!(restart.restore_with_grants(&stores.grants).unwrap().adopted.is_empty());
        assert!(work(&rig, id).child.is_none());

        if let Some(mut changed) = pending.place.clone() {
            changed.branch.push_str("-other");
            let mut redirected = pending.clone();
            redirected.place = Some(changed);
            save(&redirected);
            assert!(restart.restore_with_grants(&stores.grants).unwrap().adopted.is_empty());
            assert!(work(&rig, id).child.is_none());
        }

        save(&pending);
        let pass = restart.restore_with_grants(&stores.grants).unwrap();
        assert_eq!(pass.adopted, vec![id.clone()]);
        let recovered = work(&rig, id);
        assert_eq!(recovered.child.unwrap().native, native);
        assert_eq!(recovered.place, written.place);
        assert_eq!(pass.gone, vec![id.clone()]);
        assert_eq!(recovered.phase, Phase::Interrupted);
        let again = restart.restore_with_grants(&stores.grants).unwrap();
        assert!(again.adopted.is_empty() && again.gone.is_empty());
        assert_eq!(work(&rig, id).phase, Phase::Interrupted);
        // Repeat the crash with the exact same receipt and a reachable provider.
        save(&pending);
        let available = Dispatcher::new(&stores.tasks, &stores.people, &empty, &rig.agents, "later");
        assert_eq!(available.restore_with_grants(&stores.grants).unwrap().adopted, vec![id.clone()]);
        assert_eq!(work(&rig, id).phase, Phase::Running);
        assert!(available.restore_with_grants(&stores.grants).unwrap().adopted.is_empty());
        assert_eq!(rig.agents.seen().len(), 1);
        assert!(empty.seen().is_empty());
    }
}

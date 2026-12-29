use super::*;
use crate::assistant_tasks::{fakes::{Rig, commit_repo}, fixtures::edits, recover::current_agents};

#[test]
fn a_moved_project_or_replaced_checkout_cannot_supply_a_review() {
    let rig = Rig::new("review-source");
    assert!(commit_repo(&rig.world.root));
    let id = rig.waiting_as(&edits(&rig.world, "work"));
    rig.dispatcher("first").dispatch(&id, &rig.here()).unwrap();
    let task = rig.op(&id);
    let place = task.place.as_ref().unwrap();
    let worker = Path::new(&place.path);
    let work = worker.join("README.md");
    std::fs::write(&work, "worker change").unwrap();
    let local = rig.world.root.join("unrelated");
    std::fs::write(&local, "local change").unwrap();
    assert_eq!(review_source(&task), Ok(()));
    let moved = rig.world.root.with_file_name("relocated");
    std::fs::rename(&rig.world.root, &moved).unwrap();
    assert!(review_source(&task).is_err());
    std::fs::rename(&moved, &rig.world.root).unwrap();
    assert_eq!(review_source(&task), Ok(()));
    let mut stale = task.clone();
    stale.place.as_mut().unwrap().commit = "0".repeat(40);
    assert!(review_source(&stale).is_err());
    let mut changed = task.clone();
    changed.place.as_mut().unwrap().from = "other".into();
    assert!(review_source(&changed).is_err());
    assert_eq!(std::fs::read_to_string(work).unwrap(), "worker change");
    assert_eq!(std::fs::read_to_string(local).unwrap(), "local change");
}

#[test]
fn an_agent_or_computer_change_invalidates_the_result_even_with_a_matching_thread() {
    let rig = Rig::new("review-identity");
    let (id, _) = rig.running("first");
    let task = rig.op(&id);
    let people = rig.world.read_people();
    let owner = people.get(&task.owner).unwrap();
    assert!(current_agents(&task, owner));
    for field in 0..3 {
        let mut other = owner.clone();
        match field {
            0 => other.host = "different".into(),
            1 => other.talks.agent = "another".into(),
            _ => other.works.as_mut().unwrap().agent = "another".into(),
        }
        assert!(!current_agents(&task, &other));
    }
}

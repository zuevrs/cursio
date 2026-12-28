use super::*;
use crate::assistant_tasks::phase::Phase;
use crate::testkit::assistant_find::fixtures::{Spec, World};

#[test]
fn a_reused_question_id_cannot_redirect_a_saved_jump() {
    let mut world = World::new("branch-questions");
    let folder = world.folder("project");
    let owner = world.personal("River", &[&folder]);
    let id = world.add(Spec::new(&owner, &folder).child("worker").ask("continue"));
    let mut task = world.tasks().read().get(&id).unwrap().clone();
    task.phase = Phase::NeedsAnswer;
    let original = Target::worker(&task, 10).unwrap();
    assert!(original.waiting());
    task.asks[0].seq += 1;
    assert_ne!(Target::worker(&task, 10).unwrap(), original);
    task.asks[0].seq -= 1;
    task.round += 1;
    assert_ne!(Target::worker(&task, 10).unwrap(), original);
    task.asks[0].until = Some(11);
    assert!(Target::worker(&task, 11).is_none());
    task.phase = Phase::Running;
    assert!(!Target::worker(&task, 11).unwrap().waiting());
    task.phase = Phase::Proposed;
    assert!(Target::worker(&task, 11).unwrap().waiting());
}

#[test]
fn returning_from_a_worker_keeps_the_owners_tab_across_restart() {
    use crate::assistant_space::{Tab, View};
    use crate::workspace::assistant_space::Views;
    let owner = AssistantId::fresh(|_| false).unwrap();
    let other = AssistantId::fresh(|_| false).unwrap();
    let file = crate::testkit::scratch::fresh("branch-return").join("views");
    let mut views = Views::in_file(file.clone());
    views.set(&owner, View { tab: Tab::History, away: true });
    views.set(&other, View { tab: Tab::Tasks, away: true });
    let mut restored = Views::in_file(file.clone());
    restored.return_to(&owner);
    let next = Views::in_file(file);
    assert_eq!(next.get(&owner), Some(View { tab: Tab::History, away: false }));
    assert_eq!(next.get(&other), views.get(&other));
}

use super::{active, event::{SWEEP, WHEN_FOUR_HOURS}, fixtures::*, make::Make, record::Quota};
use crate::assistant_tasks::{phase::Phase, record::Access};

#[test]
fn work_is_scoped_and_only_acknowledged_on_delivery() {
    use crate::assistant_memory::{context::Use, fixtures::{memory_at, on}};
    use crate::assistants::agent::Part;
    let rig = Rig::new("live-context");
    let world = &rig.world;
    let id = rig.run(|p| rig.helper(p, "worker"));
    let project = rig.task(&id).project;
    let mut owners = world.people.read();
    let binding = owners.bind(&world.owner, Part::Talks, &project, &on(ACCOUNT), 7).unwrap();
    owners.attach_conversation(&world.owner, &binding, "parent-1").unwrap();
    let memory = memory_at(&crate::assistant_memory::file::place_in(&world.top));
    let who = Use { assistant: &world.owner, project: &project, host: "", account: ACCOUNT, agent: "claude",
        binding: Some(&binding), key: binding.as_str() };
    let read = || memory.read().with_work(&owners, &who, &world.tasks.read());
    let first = read();
    assert!(first.text.contains(id.as_str()));
    assert_eq!(first, read());
    assert!(memory.given(&Use { account: "other", ..who }, &first).is_err());
    memory.given(&who, &first).unwrap();
    assert!(read().text.is_empty());
    let tasks = world.tasks.read();
    assert!(active::snapshot(&tasks, &world.owner, &project, "", "other", None, 12).unwrap().empty);
    assert!(active::snapshot(&tasks, &someone(), &project, "", ACCOUNT, None, 12).unwrap().empty);
    rig.ask(&id, "Private question");
    let waiting = read();
    assert!(waiting.text.contains(id.as_str()) && !waiting.text.contains("Private question"));
    memory.given(&who, &waiting).unwrap();
    rig.edit_task(&id, |one| { one.phase = Phase::Interrupted; one.child = None; });
    let stalled = read();
    assert!(stalled.text.contains(id.as_str()));
    rig.end(&id, How::Done("Private report"));
    let finished = read();
    assert_ne!(finished, stalled);
    assert!(finished.text.contains(id.as_str()) && !finished.text.contains("Private report"));
}

#[test]
fn a_sweep_skips_its_own_run_and_unchanged_work_across_restarts() {
    let rig = Rig::new("active-sweep");
    let w = &rig.world;
    let ask = Make { assistant: w.owner.clone(), folder: w.root.clone(), name: "Review".into(),
        when: WHEN_FOUR_HOURS.into(), tz: None, brief: SWEEP.into(), access: Access::Read,
        source: parent("parent-1"), quota: Quota::default() };
    let id = w.triggers.make_check_in(&w.people, &w.tasks, ask, T0).unwrap();
    rig.run(|p| rig.arm(p, &id, T0));
    let calls = rig.agents.asked();
    rig.run(|p| { p.driver.step(T0 + 4 * 3600); });
    assert_eq!(rig.agents.asked(), calls);
    rig.run(|p| { rig.helper(p, "new-worker"); });
    let before = rig.agents.asked();
    rig.run(|p| { p.driver.step(T0 + 8 * 3600); });
    assert_eq!(rig.agents.asked(), before + 1);
}

use super::access::history_gate;
use super::fixtures::{Spec, World};
use super::history::{Memory, current};
use crate::assistant_memory::id::DecisionId;
use crate::assistant_memory::record::{Decision, Proposer, Reach, State};

#[test]
fn topic_membership_is_scoped_and_press_uses_the_current_revision() {
    let world = World::new("memory-scope");
    let place = world.folder("orchard");
    let other = world.folder("silo");
    let owner = world.personal("Nell", &[&place, &other]);
    let neighbour = world.of_project("Nell", &place);
    let note = Decision {
        id: DecisionId::fresh(|_| false).unwrap(),
        owner: owner.clone(),
        project: place.project.clone(),
        reach: Reach::Project,
        text: "Validate the release branch".into(),
        state: State::Accepted,
        proposer: Proposer::Person,
        required: false,
        source: None,
        made: 710,
        changed: 730,
        revision: 1,
        before: Vec::new(),
        other: Default::default(),
    };
    let mut rows = vec![note.clone()];
    for _ in 0..3 {
        let mut hidden = note.clone();
        hidden.id = DecisionId::fresh(|_| false).unwrap();
        rows.push(hidden);
    }
    rows[1].owner = neighbour.clone();
    rows[2].project = other.project.clone();
    rows[3].state = State::Retired;
    let labels = rows.iter().map(|one| (one.id.as_str().to_owned(), "Build tools".into())).collect();
    let hits = Memory::scoped(&owner, &place.project, &rows, labels);
    for one in &rows[1..] {
        assert!(hits.result(&format!("rule-{}", one.id.as_str())).is_none());
        assert!(hits.decision(one.id.as_str()).is_none());
    }
    let event = format!("rule-{}", note.id.as_str());
    let (key, revision, topic) = hits.result(&event).unwrap();
    assert_eq!(hits.decision(note.id.as_str()), Some((key, revision, topic)));
    assert!(hits.decision(&event).is_none());
    assert_eq!(topic, "Build tools");
    let press = |rows: &[Decision]| current(&owner, &place.project, key, revision, rows).is_some();
    assert!(press(&rows));
    assert!(!press(&rows[1..]));
    assert!(!press(&[note.clone(), note.clone()]));
    rows[0].revision += 1;
    assert!(!press(&rows));
    let refreshed = Memory::scoped(&owner, &place.project, &rows, Default::default());
    let (key, revision, topic) = refreshed.result(&event).unwrap();
    assert_eq!(refreshed.decision(note.id.as_str()), Some((key, rows[0].revision, topic)));
    assert!(topic.is_empty());
    assert_eq!(current(&owner, &place.project, key, revision, &rows), Some(note.text.as_str()));
    assert!(current(&neighbour, &place.project, key, revision, &rows).is_none());
    assert!(current(&owner, &other.project, key, revision, &rows).is_none());
}

#[test]
fn history_rebuilds_receipts_after_access_changes_in_the_same_store() {
    let mut world = World::new("history-visibility");
    let place = world.folder("atlas");
    let elsewhere = world.folder("elsewhere");
    let owner = world.personal("Lyra", &[&place, &elsewhere]);
    let other = world.of_project("Lyra", &place);
    let allowed = world.add(Spec::new(&owner, &place).child("local-branch").report("The archive is ready"));
    world.add(Spec::new(&other, &place).report("The archive is ready"));
    world.add(Spec::new(&owner, &elsewhere).report("The archive is ready"));
    world.add(Spec::new(&owner, &place).account("alternate").report("The archive is ready"));
    let visible = || {
        let people = world.people().read();
        let book = world.tasks().read();
        let mut gate = history_gate(&people, &book, &*world.ground, &owner, &place.project);
        book.all().iter().filter(|op| gate(op)).map(|op| op.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(visible(), [allowed.clone()]);
    world.people().rename(&owner, "Cedar", world.assistant(&owner).revision).unwrap();
    assert_eq!(visible(), [allowed.clone()]);
    world.people().archive(&owner, world.assistant(&owner).revision).unwrap();
    assert!(visible().is_empty());
    world.people().restore(&owner, world.assistant(&owner).revision, None).unwrap();
    assert_eq!(visible(), [allowed.clone()]);
    let task = world.tasks().read().get(&allowed).unwrap().clone();
    world.ground.sign_out(&task.executor.agent);
    assert!(visible().is_empty());
    world.ground.sign_in(&task.executor.agent, &task.account);
    assert_eq!(visible(), [allowed.clone()]);
    world.people().revoke_project(&owner, world.assistant(&owner).revision, &place.project).unwrap();
    assert!(visible().is_empty());
}

#[test]
fn report_lookup_cannot_probe_a_line_the_preview_withholds() {
    let ordinary = "Release candidate checked";
    let restricted = "Enter the verification code copied from the second device";
    let report = format!("{ordinary}\n{restricted}\nArtifacts uploaded");
    let clean = super::history::searchable_report(&report);
    assert!(clean.contains(ordinary));
    assert!(clean.contains("Artifacts uploaded"));
    assert!(!clean.contains("second device"));
}

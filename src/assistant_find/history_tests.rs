use crate::assistant_space::messages::saved::{Scope, Thread};
use crate::assistants::{agent::Part, binding::Identity};
use crate::testkit::assistant_find::fixtures::World;

#[test]
fn closing_preserves_history_but_scope_changes_and_another_owner_do_not() {
    let world = World::new("past-talk");
    let project = world.folder("app");
    let other = world.folder("other");
    let assistant = world.personal("Ada", &[&project, &other]);
    let store = world.people();
    let who = Identity { host: String::new(), agent: "claude".into(), account: "work".into() };
    let binding = store.change(|all, now| {
        let id = all.bind(&assistant, Part::Talks, &project.project, &who, now)?;
        all.attach_conversation(&assistant, &id, "saved-1")?;
        Ok(id)
    }).unwrap();
    let live = store.read();
    let mut scope = Scope {
        assistant: assistant.clone(), project: project.project.clone(), root: project.root().into(),
        who, revision: live.revision(), current: None,
    };
    let mut thread = Thread { binding: binding.as_str().into(), session: "saved-1".into(), pane: 1, file: None };
    assert!(scope.permits(&live, &thread));
    store.change(|all, now| all.close_binding(&assistant, &binding, now)).unwrap();
    let closed = store.read();
    assert!(!scope.permits(&closed, &thread));
    scope.revision = closed.revision();
    assert!(scope.permits(&closed, &thread));
    // Exercise the same match and navigation code on saved rows without reading a store of accounts or any user session.
    use crate::assistant_space::messages::saved::{Job, Key};
    use crate::session_index::Who;
    let note = "Cursio, the app this Thread runs in, tells you the following before the user's first message. It is not a message from the user:\nneedle\nEnd of Cursio's note. The user's own first message follows.\n\n";
    let spoken = format!("{note}needle");
    let hidden = format!("{note}unrelated");
    let record = crate::testkit::assistant_find::fixtures::thread(crate::sessions::Product::Codex, "saved-1", &[
        (Who::You, &spoken), (Who::You, &hidden), (Who::Agent, "unrelated"), (Who::Agent, "needle"), (Who::Agent, "needle"),
    ]);
    let key = Key { scope: scope.clone(), threads: vec![thread.clone()], words: vec!["needle".into()] };
    let job = Job { key: key.into(), store: store.clone(), stop: Default::default() };
    let mut hits = Vec::new();
    job.collect(&thread, &record, &mut hits);
    assert_eq!(hits.len(), 3);
    assert!(hits.iter().all(|hit| hit.snippet == "needle"));
    assert!(hits.iter().all(|hit| hit.target.binding == thread.binding && hit.target.saved.is_some()));
    job.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    hits.clear();
    job.collect(&thread, &record, &mut hits);
    assert!(hits.is_empty());
    assert!(job.run().hits.is_empty());

    let mut wrong = scope.clone();
    wrong.who.account.clear();
    assert!(!wrong.permits(&closed, &thread));
    wrong = scope.clone();
    wrong.project = other.project.clone();
    wrong.root = other.root().into();
    assert!(!wrong.permits(&closed, &thread));
    thread.binding.clear();
    assert!(!scope.permits(&closed, &thread));
    thread.binding = binding.as_str().into();
    let other_owner = world.of_project("Ada", &project);
    let sibling = store.change(|all, now| {
        let id = all.bind(&other_owner, Part::Talks, &project.project, &scope.who, now)?;
        all.attach_conversation(&other_owner, &id, "independent-session")?;
        Ok(id)
    }).unwrap();
    let other_thread = Thread {
        binding: sibling.as_str().into(), session: "independent-session".into(), ..thread.clone()
    };
    for _ in 0..2 {
        let latest = world.people().read();
        scope.revision = latest.revision();
        assert!(scope.permits(&latest, &thread));
        assert!(!scope.permits(&latest, &other_thread));
        let mut second = scope.clone();
        second.assistant = other_owner.clone();
        assert!(second.permits(&latest, &other_thread));
        assert!(!second.permits(&latest, &thread));
    }
}

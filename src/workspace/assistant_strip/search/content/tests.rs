use super::*;
use crate::assistant_rooms::transcript::{RoomEntry, TopicDivider};
use crate::assistants::{agent::Part, binding::Identity};
use crate::testkit::assistant_find::fixtures::{Spec, World, thread};

fn sources(world: &World, project: &ProjectId) -> Sources {
    Sources {
        people: world.people(), tasks: world.tasks(), memory: Memory::at(world.top.join("memory.json")),
        here: project.clone(), data: world.top.clone(), revision: world.people().read().revision(), enabled: false,
    }
}

fn request(sources: &Sources, word: &str) -> Request {
    Request { sources: sources.clone(), keys: Vec::new(), index: None, words: vec![word.into()], stop: Default::default(), limited: false }
}

#[test]
fn same_name_does_not_transfer_an_approved_decision_or_a_completed_task() {
    let mut world = World::new("bot-search");
    let a = world.folder("north/app");
    let b = world.folder("south/app");
    let north = world.of_project("Ada", &a);
    let south = world.of_project("Ada", &b);
    let source = sources(&world, &a.project);
    let people = source.snapshot().unwrap();
    let anchor = Anchor::check(&people, &north, &a.project).unwrap();
    let accepted = source.memory.change(|book, now| book.save(&anchor, "Retain the lighthouse", None, now)).unwrap();
    source.memory.change(|book, now| book.put_forward(&anchor, "Private lighthouse", None, now)).unwrap();
    let task = world.add(Spec::new(&south, &b).account("").report("Found the lighthouse"));
    world.add(Spec::new(&north, &a).account("").title("lighthouse"));
    world.add(Spec::new(&north, &b).account("").report("Foreign lighthouse"));
    let page = request(&source, "lighthouse").run().unwrap();
    assert_eq!(page.hits.len(), 2);
    let note = &page.hits[0];
    assert!(matches!(&note.target, Target::Memory { id, .. } if id == accepted.as_str()));
    assert_eq!((&note.owner, &note.project), (&Some(north.clone()), &a.project));
    assert!(source.note_current(note, &people));
    let Target::Task(hit) = &page.hits[1].target else { panic!() };
    assert_eq!(hit.task, task.as_str());
    assert_eq!((&page.hits[1].owner, &page.hits[1].project), (&Some(south.clone()), &b.project));
    assert!(source.task(hit).is_some());
    world.people().archive(&north, world.assistant(&north).revision).unwrap();
    world.people().archive(&south, world.assistant(&south).revision).unwrap();
    assert!(!source.note_current(note, &world.people().read()));
    assert!(source.task(hit).is_none());
    assert!(request(&source, "lighthouse").run().is_none());
    assert!(request(&sources(&world, &a.project), "lighthouse").run().unwrap().hits.is_empty());
}

#[test]
fn old_topic_keeps_its_turn_and_loses_access_on_revocation() {
    let world = World::new("bot-room-search");
    let app = world.folder("app");
    let other = world.folder("other");
    let owner = world.personal("Ada", &[&app, &other]);
    let source = sources(&world, &app.project);
    let id = RoomId::fresh().unwrap();
    let mut room = Room::new(id.clone(), "Design", app.project.clone(), vec![owner.clone()]);
    room.history.append(RoomEntry { sender: Sender::Assistant(owner.clone()), timestamp: 1, text: "Old lantern".into(), turn_id: "old".into() });
    room.history.new_topic(TopicDivider::from_command("/new Today", None, 2).unwrap());
    room.history.append(RoomEntry { sender: Sender::User, timestamp: 3, text: "Recent".into(), turn_id: "new".into() });
    let path = RoomStore::folder(&world.top, &app.project).join(id.as_str()).with_extension("json");
    RoomStore::create(path, room).unwrap();
    let page = request(&source, "lantern").run().unwrap();
    assert_eq!(page.hits.len(), 1);
    let hit = &page.hits[0];
    assert!(matches!(&hit.target, Target::Room { turn, entry: 0, .. } if turn == "old"));
    assert!(source.room_current(hit, &source.snapshot().unwrap()));
    assert!(request(&sources(&world, &other.project), "lantern").run().unwrap().hits.is_empty());
    world.people().revoke_project(&owner, world.assistant(&owner).revision, &app.project).unwrap();
    assert!(!source.room_current(hit, &world.people().read()));
    assert!(request(&sources(&world, &app.project), "lantern").run().unwrap().hits.is_empty());
}

#[test]
fn an_old_reply_needs_the_original_owner_project_and_binding() {
    use crate::session_index::Who;
    let world = World::new("bot-old-reply");
    let a = world.folder("a");
    let b = world.folder("b");
    let owner = world.of_project("Ada", &a);
    let other = world.of_project("Ada", &b);
    let who = Identity { host: String::new(), agent: "claude".into(), account: String::new() };
    let binding = world.people().bind(&owner, Part::Talks, &a.project, &who).unwrap();
    world.people().attach_conversation(&owner, &binding, "older").unwrap();
    let people = world.people().read();
    let item = saved::Thread { binding: binding.as_str().into(), session: "older".into(), pane: 1, file: None };
    let scope = saved::Scope { assistant: owner.clone(), project: a.project.clone(), who, revision: people.revision(), root: a.root().into(), current: None };
    assert!(scope.permits(&people, &item));
    let wrong = saved::Scope { assistant: other, project: b.project, root: b.path, ..scope.clone() };
    assert!(!wrong.permits(&people, &item));
    let key = saved::Key { scope, threads: vec![item.clone()], words: vec!["lantern".into()] };
    let job = saved::Job { key: Arc::new(key), store: world.people(), stop: Default::default() };
    let log = thread(crate::sessions::Product::Claude, "older", &[(Who::Agent, "lantern"), (Who::You, "next"), (Who::Agent, "latest")]);
    let mut hits = Vec::new();
    job.collect(&item, &log, &mut hits);
    assert_eq!(hits.len(), 1);
    let place = hits[0].target.saved.as_ref().unwrap();
    assert_eq!(place.exact(), (crate::session_index::anchor_of("lantern"), 0));
    world.people().archive(&owner, world.assistant(&owner).revision).unwrap();
    assert!(!place.key.scope.permits(&world.people().read(), place.thread()));
    assert!(job.open(place).is_none());
}

#[test]
fn a_late_worker_cannot_publish_after_typing_the_same_query_again() {
    let world = World::new("bot-query");
    let app = world.folder("here");
    let source = sources(&world, &app.project);
    let mut flight = super::super::Flight::default();
    let mut first = request(&source, "lantern");
    first.stop = flight.start();
    let intermediate = flight.start();
    let mut last = request(&source, "lantern");
    last.stop = flight.start();
    assert!(first.run().is_none());
    assert!(intermediate.load(Ordering::Acquire));
    assert!(last.run().is_some());
    let closing = flight.start();
    flight.cancel();
    assert!(closing.load(Ordering::Acquire));
}

#[test]
fn an_indexed_task_reply_from_another_project_never_counts() {
    use crate::testkit::assistant_find::fixtures::index;
    let mut world = World::new("bot-foreign-reply");
    let app = world.folder("app");
    let other = world.folder("other");
    let owner = world.of_project("Ada", &app);
    let task = world.add(Spec::new(&owner, &app).child("worker").report("Complete"));
    let gated = Gated::read(&world.people(), &world.tasks(), &*world.ground);
    let find = |root| {
        let mut reply = thread(crate::sessions::Product::Claude, "worker", &[(crate::session_index::Who::Agent, "lighthouse")]);
        Arc::get_mut(&mut reply).unwrap().cwd = root;
        engine::completed(&gated, Some(&index(vec![reply])), Words::parse("lighthouse").unwrap(),
            &engine::Limits::default(), &AtomicBool::new(false), |_| true)
    };
    let foreign = find(other.root());
    assert!(foreign.hits.is_empty());
    assert_eq!(foreign.more, 0);
    let valid = find(app.root());
    assert_eq!(valid.hits.len(), 1);
    assert_eq!(valid.hits[0].task, task.as_str());
}

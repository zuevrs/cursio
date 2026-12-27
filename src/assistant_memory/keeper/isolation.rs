use super::*;
use crate::assistant_memory::fixtures::{memory_at, on, place as memory_file, project};
use crate::assistant_memory::scope::Anchor;
use crate::assistants::agent::Part;
use crate::assistants::fixtures::{allowed, of_project, personal, place, store_at};
use crate::assistants::record::Draft;

#[test]
fn a_personal_thread_cannot_inherit_the_only_project_assistants_memory() {
    let store = store_at(&place("personal-recipient"));
    let memory = memory_at(&memory_file("personal-recipient"));
    let app = project("/work/app");
    let own = store.create(of_project("Release", "/work/app")).unwrap();
    let other = store.create(Draft { allowed: vec![allowed("/work/app")], ..personal("Review") }).unwrap();
    let binding = store.bind(&other, Part::Talks, &app, &on("work")).unwrap();
    store.attach_conversation(&other, &binding, "personal-review").unwrap();
    let at = Anchor::check(&store.read(), &own, &app).unwrap();
    memory.change(|book, now| book.save(&at, "Keep artifacts", None, now)).unwrap();
    let keeper = Decided::new(memory, store);
    let mut ask = Ask { project: Some(app), account: "work".into(), ..Ask::default() };
    assert_eq!(keeper.read(&ask).unwrap().len(), 1);
    ask.thread = Some("personal-review".into());
    assert!(keeper.read(&ask).is_err());
}

#[test]
fn a_partly_readable_directory_cannot_turn_a_private_thread_into_project_work() {
    let path = place("partial-directory");
    let store = store_at(&path);
    let memory = memory_at(&memory_file("partial-directory"));
    let app = project("/work/app");
    let own = store.create(of_project("Builder", "/work/app")).unwrap();
    let at = Anchor::check(&store.read(), &own, &app).unwrap();
    memory.change(|book, now| book.save(&at, "Keep symbols", None, now)).unwrap();
    let keeper = Decided::new(memory, store.clone());
    let mut ask = Ask { project: Some(app), thread: Some("review".into()), ..Ask::default() };
    let original = std::fs::read(&path).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&original).unwrap();
    doc["assistants"].as_array_mut().unwrap().push(serde_json::json!({"bindings":[{"conversation":"review"}]}));
    crate::atomic_file::write(&path, &serde_json::to_vec(&doc).unwrap(), crate::atomic_file::PRIVATE).unwrap();
    assert!(!store.read().unread().is_empty());
    assert!(keeper.read(&ask).is_err());
    assert!(keeper.read_of(&own, &ask).is_err());
    crate::atomic_file::write(&path, &original, crate::atomic_file::PRIVATE).unwrap();
    assert_eq!(keeper.read(&ask).unwrap().len(), 1);
    assert_eq!(keeper.read_of(&own, &ask).unwrap().len(), 1);
    for invalid in ["", "  ", "review\n", "../review", " review", "review "] {
        ask.thread = Some(invalid.into());
        assert!(keeper.read(&ask).is_err());
    }
}

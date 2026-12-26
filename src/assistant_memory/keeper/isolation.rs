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

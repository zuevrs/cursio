use super::topic_files::topic_markdown;
use crate::assistant_memory::{fixtures, topic_files::Document};

#[test]
fn confirmed_edit_reopens_from_memory_with_undo_and_no_deleted_markdown() {
    let path = fixtures::place("topic-document");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let source = fixtures::source("origin");
    let memory = fixtures::memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Store weights in grams", Some(source.clone()), now)).unwrap();
    let load = || {
        let book = fixtures::memory_at(&path).inspect();
        let one = book.get(&id).unwrap();
        let name = "Measures / units";
        let file = Document::new(&path, &world.mira, &world.app, name, topic_markdown(name, &[(0, one)]).unwrap());
        file.open(false).unwrap();
        assert_eq!(file.block(0).unwrap(), one.text);
        assert_eq!(one.source.as_ref(), Some(&source));
        (file, one.clone())
    };
    let (before, one) = load();
    let changed = "Use metric units for all quantities";
    memory.change(|book, now| {
        before.verify().unwrap();
        book.edit(&at, &id, one.revision, changed, now)
    }).unwrap();
    assert!(before.verify().is_err());
    let (after, two) = load();
    assert_eq!(two.text, changed);
    assert_eq!((&two.state, &two.reach, two.required, two.made), (&one.state, &one.reach, one.required, one.made));
    assert!(memory.change(|book, now| book.edit(&at, &id, one.revision, "obsolete", now)).is_err());
    after.verify().unwrap();
    memory.change(|book, now| book.undo(&at, &id, two.revision, now)).unwrap();
    assert!(after.verify().is_err());
    let (restored, three) = load();
    assert_eq!(one.text, three.text);
    memory.change(|book, _| book.remove(&id, three.revision)).unwrap();
    assert!(restored.verify().is_err());
    assert!(fixtures::memory_at(&path).inspect().get(&id).is_none());
}

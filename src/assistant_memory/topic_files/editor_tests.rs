use super::*;
use crate::assistant_memory::fixtures;

#[test]
fn editor_line_endings_survive_a_competing_revision_and_repeated_review() {
    let path = fixtures::place("topic-editor");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let source = fixtures::source("design");
    let (id, other) = memory.change(|book, now| {
        let id = book.save(&at, "Pack in pairs", Some(source.clone()), now)?;
        let other = book.save(&at, "Label the carton", None, now)?;
        Ok((id, other))
    }).unwrap();
    let book = memory.inspect();
    let project = &world.app;
    let owner = &world.mira;
    let name = "Dispatch [local]";
    let project_file = |book: &Book| Document::projection(&path, owner, project, name,
        &[(0, book.get(&id).unwrap()), (1, book.get(&other).unwrap())]).unwrap();
    let doc = project_file(&book);
    doc.open(None).unwrap();
    let disk = doc.location().unwrap();
    let proposal = doc.body.replace("Pack in pairs", "Pack individually").replace('\n', "\r\n");
    atomic_file::write(&disk, proposal.as_bytes(), atomic_file::PRIVATE).unwrap();
    let seen = doc.inspect().unwrap();
    assert_eq!(seen.edits, Some(vec![(0, "Pack individually".into())]));
    let original = book.get(&id).unwrap();
    memory.change(|book, now| book.edit(&at, &id, original.revision, "Pack in crates", now)).unwrap();
    let book = memory.inspect();
    let current = project_file(&book);
    assert!(!disk.exists());
    assert!(current.open(None).is_err());
    assert_eq!(fs::read(&disk).unwrap(), proposal.as_bytes());
    assert!(current.open(Some(&seen)).is_err());
    for _ in 0..2 {
        assert!(current.open(None).is_err());
        assert!(current.inspect().unwrap().edits.is_none());
        assert_eq!(fs::read(&disk).unwrap(), proposal.as_bytes());
    }
    let fresh = current.inspect().unwrap();
    current.open(Some(&fresh)).unwrap();
    assert_eq!(current.block(0).unwrap(), book.get(&id).unwrap().text);
    assert_eq!(book.get(&id).unwrap().source.as_ref(), Some(&source));
    assert!(fs::read_dir(disk.parent().unwrap()).unwrap().filter_map(Result::ok)
        .any(|entry| private_bytes(&entry.path().join(&doc.filename), LIMIT).is_ok_and(|bytes| bytes == proposal.as_bytes())));
}

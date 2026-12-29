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

#[test]
fn independent_topics_keep_live_drafts_across_confirmation_and_undo() {
    let path = fixtures::place("parallel-topics");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let peer = fixtures::memory_at(&path);
    let source = fixtures::source("dispatch");
    let (a, b) = memory.change(|book, now| {
        let a = book.save(&at, "Inventory by bin", Some(source.clone()), now)?;
        let b = book.save(&at, "Check the seals", None, now)?;
        let revision = book.get(&a).unwrap().revision;
        book.require(&at, &a, revision, true, now)?;
        Ok((a, b))
    }).unwrap();
    let before = memory.inspect();
    let open = |name, row: &Decision| {
        let doc = Document::projection(&path, &world.mira, &world.app, name, &[(0, row)]).unwrap();
        doc.open(None).unwrap();
        doc
    };
    let first = before.get(&a).unwrap();
    let second = before.get(&b).unwrap();
    let stock = open("Inventory", first);
    let shipping = open("Shipping", second);
    let draft = |doc: &Document, row: &Decision, words: &str| {
        let bytes = doc.body.replace(&row.text, words).replace('\n', "\r\n");
        atomic_file::write(&doc.location().unwrap(), bytes.as_bytes(), atomic_file::PRIVATE).unwrap();
        doc.inspect().unwrap()
    };
    let left = draft(&stock, first, "Inventory by shelf");
    let right = draft(&shipping, second, "Inspect every seal");
    memory.change(|book, now| {
        left.apply(&stock, std::slice::from_ref(first), book, &at, now, || unreachable!())
    }).unwrap();
    assert!(left.verify(&stock).is_err());
    right.verify(&shipping).unwrap();
    let updated = peer.inspect();
    let saved = updated.get(&a).unwrap();
    assert_eq!(saved.source.as_ref(), Some(&source));
    assert_eq!((&saved.reach, saved.required), (&first.reach, first.required));
    let live = open("Inventory", saved);
    assert_eq!(live.block(0).unwrap(), "Inventory by shelf");
    peer.change(|book, now| book.undo(&at, &a, saved.revision, now)).unwrap();
    assert!(live.verify().is_err());
    right.verify(&shipping).unwrap();
    let restored = memory.inspect();
    let stock = open("Inventory", restored.get(&a).unwrap());
    assert_eq!(stock.block(0).unwrap(), first.text);
    let current = shipping.inspect().unwrap();
    peer.change(|book, now| {
        current.apply(&shipping, std::slice::from_ref(second), book, &at, now, || unreachable!())
    }).unwrap();
    stock.verify().unwrap();
    assert_eq!(open("Shipping", memory.inspect().get(&b).unwrap()).block(0).unwrap(), "Inspect every seal");
}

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
        let file = Document::projection(&path, &world.mira, &world.app, name, &[(0, one)]).unwrap();
        file.open(None).unwrap();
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

#[test]
fn disk_proposals_need_the_reviewed_bytes_and_live_scope_before_book_edit() {
    let path = fixtures::place("topic-review");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Leave spare capacity", None, now)).unwrap();
    let book = memory.inspect();
    let one = book.get(&id).unwrap();
    let rows = [(0, one)];
    let name = "Planning";
    let doc = Document::projection(&path, &world.mira, &world.app, name, &rows).unwrap();
    assert!(Document::projection(&path, &world.pavel, &world.app, name, &rows).is_none());
    assert!(Document::projection(&path, &world.mira, &world.other_app, name, &rows).is_none());
    doc.open(None).unwrap();
    let disk = doc.location().unwrap();
    let generated = std::fs::read_to_string(&disk).unwrap();
    let write = |text: &str| crate::atomic_file::write(&disk, text.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    write(&generated.replace(&one.text, "Reserve a buffer"));
    let first = doc.inspect().unwrap();
    let apply = |review: &super::topic_files::Snapshot| memory.change(|book, now| {
        review.apply(&doc, std::slice::from_ref(one), book, &at, now, || super::Fault::Text("stale".into()))
    });
    write(&generated.replace(&one.text, "Allow for growth"));
    assert!(apply(&first).is_err());
    assert_eq!(memory.inspect().get(&id), Some(one));
    let base = disk.with_extension("base");
    let reviewed = doc.inspect().unwrap();
    crate::atomic_file::write(&base, b"cut", crate::atomic_file::PRIVATE).unwrap();
    assert!(apply(&reviewed).is_err());
    assert!(doc.open(Some(&reviewed)).is_err());
    assert_eq!(memory.inspect().get(&id), Some(one));
    let partial = doc.inspect().unwrap();
    std::fs::remove_file(&base).unwrap();
    assert!(apply(&partial).is_err());
    assert_eq!(memory.inspect().get(&id), Some(one));
    let latest = doc.inspect().unwrap();
    apply(&latest).unwrap();
    assert!(apply(&latest).is_err());
    let saved = memory.inspect();
    let changed = saved.get(&id).unwrap();
    assert_eq!(changed.text, "Allow for growth");
    assert_eq!((&changed.reach, changed.required, &changed.source), (&one.reach, one.required, &one.source));
    memory.change(|book, now| book.undo(&at, &id, changed.revision, now)).unwrap();
    assert_eq!(memory.inspect().get(&id).unwrap().text, one.text);
}

#[test]
fn unsafe_receipt_aborts_the_whole_turn_then_retry_keeps_the_external_save() {
    let path = fixtures::place("topic-retry");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Use sealed containers", None, now)).unwrap();
    let book = memory.inspect();
    let one = book.get(&id).unwrap();
    let doc = Document::projection(&path, &world.mira, &world.app, "Packaging", &[(0, one)]).unwrap();
    doc.open(None).unwrap();
    let disk = doc.location().unwrap();
    let base = disk.with_extension("base");
    let alias = path.with_extension("alias");
    let proposal = std::fs::read_to_string(&disk).unwrap().replace(&one.text, "Use returnable containers");
    crate::atomic_file::write(&disk, proposal.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    let review = doc.inspect().unwrap();
    std::fs::hard_link(&base, &alias).unwrap();
    let change = || memory.change(|book, now| book.edit(&at, &id, one.revision, "Check the seal", now));
    assert!(change().is_err());
    assert_eq!(memory.inspect().get(&id), Some(one));
    assert_eq!(std::fs::read_to_string(&disk).unwrap(), proposal);
    assert!(doc.open(Some(&review)).is_err());
    std::fs::remove_file(alias).unwrap();
    change().unwrap();
    assert!(change().is_err());
    assert_eq!(memory.inspect().get(&id).unwrap().text, "Check the seal");
    assert!(!disk.exists() && !base.exists());
    let saved = std::fs::read_dir(disk.parent().unwrap()).unwrap().filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .any(|entry| std::fs::read_to_string(entry.path().join(disk.file_name().unwrap())).ok().as_ref() == Some(&proposal));
    assert!(saved);
}

#[test]
fn matching_sidecar_alone_cannot_destroy_user_text_on_invalidation() {
    let path = fixtures::place("topic-pair");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Store samples upright", None, now)).unwrap();
    let old = memory.inspect();
    let row = old.get(&id).unwrap();
    let make = |name| Document::projection(&path, &world.mira, &world.app, name, &[(0, row)]).unwrap();
    let first = make("Labels");
    let second = make("Lab / [storage]");
    first.open(None).unwrap();
    second.open(None).unwrap();
    let disk = first.location().unwrap();
    let other = second.location().unwrap();
    let draft = std::fs::read_to_string(&disk).unwrap().replace(&row.text, "Place in a padded box");
    let hash = crate::sha256::hex(draft.as_bytes());
    crate::atomic_file::write(&disk, draft.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    crate::atomic_file::write(&disk.with_extension("base"), hash.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    memory.change(|book, _| book.remove(&id, row.revision)).unwrap();
    assert!(!disk.exists() && !other.exists());
    let mut kept = Vec::new();
    for entry in std::fs::read_dir(disk.parent().unwrap()).unwrap() {
        let folder = entry.unwrap().path();
        if folder.is_dir() {
            assert!(!folder.join(other.file_name().unwrap()).exists());
            if let Ok(bytes) = std::fs::read(folder.join(disk.file_name().unwrap())) {
                kept.push(bytes);
            }
        }
    }
    assert_eq!(kept, vec![draft.into_bytes()]);
}

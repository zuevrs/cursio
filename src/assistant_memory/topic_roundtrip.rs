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

#[test]
fn editor_replacement_and_recreated_receipt_require_a_new_review_even_for_identical_bytes() {
    let path = fixtures::place("topic-recreated");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Use a glass liner", None, now)).unwrap();
    let book = memory.inspect();
    let row = book.get(&id).unwrap();
    let doc = Document::projection(&path, &world.mira, &world.app, "Materials", &[(0, row)]).unwrap();
    doc.open(None).unwrap();
    let disk = doc.location().unwrap();
    let base = disk.with_extension("base");
    let generated = std::fs::read(&disk).unwrap();
    let proposal = String::from_utf8(generated.clone()).unwrap().replace(&row.text, "Use a ceramic insert");
    let write = |path: &std::path::Path, data: &[u8]| crate::atomic_file::write(path, data, crate::atomic_file::PRIVATE).unwrap();
    write(&disk, proposal.as_bytes());
    let apply = |review: &super::topic_files::Snapshot| memory.change(|book, now| {
        review.apply(&doc, std::slice::from_ref(row), book, &at, now, || super::Fault::Text("stale".into()))
    });
    for file in [&disk, &base] {
        let seen = doc.inspect().unwrap();
        let same = std::fs::read(file).unwrap();
        write(file, &same);
        assert!(apply(&seen).is_err());
        assert!(doc.open(Some(&seen)).is_err());
        let again = doc.inspect().unwrap();
        std::fs::remove_file(file).unwrap();
        write(file, &same);
        assert!(apply(&again).is_err());
        assert!(doc.open(Some(&again)).is_err());
        assert_eq!(memory.inspect().get(&id), Some(row));
        assert_eq!(std::fs::read_to_string(&disk).unwrap(), proposal);
    }
    write(&disk, &generated);
    assert!(doc.verify().is_err());
    doc.open(None).unwrap();
    write(&disk, proposal.as_bytes());
    apply(&doc.inspect().unwrap()).unwrap();
    let saved = memory.inspect();
    let accepted = saved.get(&id).unwrap();
    let next = Document::projection(&path, &world.mira, &world.app, "Materials", &[(0, accepted)]).unwrap();
    next.open(None).unwrap();
    assert_eq!(next.block(0).unwrap(), accepted.text);
}

#[test]
fn competing_decision_returns_the_editor_save_to_review_without_rebinding_stale_rows() {
    let path = fixtures::place("topic-competing");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Record the departure", None, now)).unwrap();
    let more = memory.change(|book, now| book.save(&at, "Check the platform", None, now)).unwrap();
    let second = world.anchor(&world.ola, &world.app);
    let sibling = memory.change(|book, now| book.save(&second, "Note the boarding time", None, now)).unwrap();
    let book = memory.inspect();
    let row = book.get(&id).unwrap();
    let other = book.get(&more).unwrap();
    let doc = Document::projection(&path, &world.mira, &world.app, "Itinerary", &[(0, other), (1, row)]).unwrap();
    doc.open(None).unwrap();
    let disk = doc.location().unwrap();
    let proposal = std::fs::read_to_string(&disk).unwrap().replace(&row.text, "Record the arrival");
    crate::atomic_file::write(&disk, proposal.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    let reviewed = doc.inspect().unwrap();
    memory.change(|book, now| book.edit(&at, &id, row.revision, "Record both times", now)).unwrap();
    let current = memory.inspect();
    let next = Document::projection(&path, &world.mira, &world.app, "Itinerary",
        &[(0, current.get(&id).unwrap()), (1, current.get(&more).unwrap())]).unwrap();
    let separate = Document::projection(&path, &world.ola, &world.app, "Itinerary",
        &[(0, current.get(&sibling).unwrap())]).unwrap();
    separate.open(None).unwrap();
    assert_eq!(separate.block(0).unwrap(), current.get(&sibling).unwrap().text);
    assert!(!disk.exists());
    assert!(next.open(None).is_err());
    assert_eq!(std::fs::read_to_string(&disk).unwrap(), proposal);
    assert!(next.inspect().unwrap().edits.is_none());
    assert!(next.open(Some(&reviewed)).is_err());
    assert!(next.open(None).is_err());
    next.open(Some(&next.inspect().unwrap())).unwrap();
    next.open(None).unwrap();
    assert_eq!(next.block(0).unwrap(), current.get(&id).unwrap().text);
    separate.verify().unwrap();
}

#[test]
fn rejection_of_a_later_replacement_leaves_even_the_in_memory_book_untouched() {
    let path = fixtures::place("topic-batch");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let (a, b) = memory.change(|book, now| {
        Ok((book.save(&at, "Keep the inlet open", None, now)?, book.save(&at, "Close the vent", None, now)?))
    }).unwrap();
    let mut book = memory.inspect();
    let rows = [book.get(&a).unwrap().clone(), book.get(&b).unwrap().clone()];
    let doc = Document::projection(&path, &world.mira, &world.app, "Ventilation", &[(0, &rows[0]), (1, &rows[1])]).unwrap();
    doc.open(None).unwrap();
    let disk = doc.location().unwrap();
    let proposal = std::fs::read_to_string(&disk).unwrap().replace(&rows[0].text, "Check the airflow").replace(&rows[1].text, "Check the airflow");
    crate::atomic_file::write(&disk, proposal.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    let review = doc.inspect().unwrap();
    assert!(review.edits.is_some());
    assert!(review.apply(&doc, &rows, &mut book, &at, 2000, || super::Fault::Text("stale".into())).is_err());
    assert_eq!(book.get(&a), Some(&rows[0]));
    assert_eq!(book.get(&b), Some(&rows[1]));
    assert_eq!(std::fs::read_to_string(&disk).unwrap(), proposal);
}

#[test]
fn interrupted_after_invalidation_reoffers_the_proposal_only_against_the_unpublished_book() {
    let path = fixtures::place("topic-publish");
    let world = fixtures::people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = fixtures::memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Use a paper sleeve", None, now)).unwrap();
    let old = memory.inspect();
    let one = old.get(&id).unwrap();
    let doc = Document::projection(&path, &world.mira, &world.app, "Cover", &[(0, one)]).unwrap();
    doc.open(None).unwrap();
    let disk = doc.location().unwrap();
    let proposal = std::fs::read_to_string(&disk).unwrap().replace(&one.text, "Use a cotton sleeve");
    crate::atomic_file::write(&disk, proposal.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    let seen = doc.inspect().unwrap();
    let mut staged = old.clone();
    seen.apply(&doc, std::slice::from_ref(one), &mut staged, &at, 2000, || super::Fault::Text("stale".into())).unwrap();
    // Stop at the boundary between the two publications in Memory::change.
    super::topic_files::Versions::of(&old).invalidate(&path, &staged).unwrap();
    assert!(!disk.exists());
    assert_eq!(memory.inspect().get(&id), Some(one));
    assert!(doc.open(None).is_err());
    assert_eq!(std::fs::read_to_string(&disk).unwrap(), proposal);
    let fresh = doc.inspect().unwrap();
    memory.change(|book, now| {
        fresh.apply(&doc, std::slice::from_ref(one), book, &at, now, || super::Fault::Text("stale".into()))
    }).unwrap();
    let current = memory.inspect();
    let next = Document::projection(&path, &world.mira, &world.app, "Cover", &[(0, current.get(&id).unwrap())]).unwrap();
    next.open(None).unwrap();
    next.open(None).unwrap();
    assert_eq!(next.block(0).unwrap(), staged.get(&id).unwrap().text);
}

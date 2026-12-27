use super::*;
use crate::assistant_memory::fixtures::{memory_at, people, place, work, work_of};

#[test]
fn an_interrupted_start_and_late_receipt_recover_from_the_current_file() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let path = place("delivery-recovery");
    let memory = memory_at(&path);
    let save = |text| memory.change(|book, now| book.save(&at, text, None, now)).unwrap();
    let keep = save("Keep artifacts");
    let edit = save("Archive drafts");
    let remove = save("Include previews");
    let who = work(&world, "task-a");
    let first = memory.read().context(&world.all, &who);
    assert_eq!(first.items.len(), 3);
    let reopened = memory_at(&path);
    assert_eq!(reopened.read().context(&world.all, &who), first);
    reopened.change(|book, now| {
        book.edit(&at, &edit, 1, "Archive releases", now)?;
        book.remove(&remove, 1)?;
        Ok(())
    }).unwrap();
    memory.given(&who, &first).unwrap();
    let book = reopened.read();
    assert_eq!((book.given_count(&keep), book.given_count(&edit), book.given_count(&remove)), (1, 0, 0));
    let retry = book.context(&world.all, &who);
    assert_eq!(retry.items, [Item { decision: edit, revision: 2 }]);
    reopened.given(&who, &retry).unwrap();
    memory.given(&who, &first).unwrap();
    assert!(memory.read().context(&world.all, &who).items.is_empty());
    assert_eq!(memory.read().context(&world.all, &work(&world, "task-b")).items.len(), 2);
}

#[test]
fn personal_memory_stays_with_its_project_across_resume_and_overflow() {
    let world = people();
    let memory = memory_at(&place("personal-resume-budget"));
    let at = world.anchor(&world.ola, &world.app);
    let other = world.anchor(&world.ola, &world.other_app);
    memory.change(|book, now| {
        for i in 0..MOST_CONTEXT_ITEMS + 4 {
            book.save(&at, &format!("note {i}"), None, now)?;
        }
        book.save(&other, "Other folder", None, now)
    }).unwrap();
    let who = work_of(&world.ola, &world.app, "task-a");
    let first = memory.read().context(&world.all, &who);
    assert_eq!((first.items.len(), first.left_out), (MOST_CONTEXT_ITEMS, 4));
    assert!(first.text.chars().count() <= MOST_CONTEXT_LETTERS);
    memory.given(&who, &first).unwrap();
    let book = memory.read();
    let resumed = book.context(&world.all, &who);
    assert_eq!((resumed.items.len(), resumed.already, resumed.left_out), (0, MOST_CONTEXT_ITEMS, 4));
    assert!(book.context(&world.all, &work(&world, "task-b")).items.is_empty());
    let elsewhere = book.context(&world.all, &Use { project: &world.other_app, ..who });
    assert_eq!(elsewhere.items.len(), 1);
    assert!(elsewhere.items.iter().all(|item| !first.items.contains(item)));
}

#[test]
fn a_bound_receipt_cannot_hide_a_decision_from_another_key_after_restart() {
    let mut world = people();
    let a = world.conversation_of_mira("first", "work");
    let b = BindingId::fresh(|_| false).unwrap();
    let path = place("bound-receipt");
    let memory = memory_at(&path);
    let at = world.anchor(&world.mira, &world.app);
    memory.change(|book, now| book.save(&at, "Use metric units", None, now)).unwrap();
    let first = Use { binding: Some(&a), ..work(&world, a.as_str()) };
    let second = work(&world, b.as_str());
    let pending = memory.read().context(&world.all, &first);
    assert_eq!(pending.items.len(), 1);
    let wrong = Use { key: b.as_str(), ..first };
    assert!(memory.given(&wrong, &pending).is_err());
    assert!(memory.given(&second, &pending).is_err());
    let reopened = memory_at(&path);
    assert_eq!(reopened.read().context(&world.all, &first), pending);
    reopened.given(&first, &pending).unwrap();
    memory.given(&first, &pending).unwrap();
    let book = memory_at(&path).read();
    assert_eq!(book.context(&world.all, &first).already, 1);
    assert_eq!(book.context(&world.all, &second).items, pending.items);
    assert!(book.context(&world.all, &work_of(&world.ola, &world.app, b.as_str())).items.is_empty());
}

#[test]
fn review_survives_restart_without_resending_or_reviving_a_removed_version() {
    let world = people();
    let path = place("personal-review");
    let memory = memory_at(&path);
    let at = world.anchor(&world.ola, &world.app);
    let other = world.anchor(&world.mira, &world.app);
    let id = memory.change(|book, now| book.save(&at, "Keep drafts", None, now)).unwrap();
    let first = work_of(&world.ola, &world.app, "first");
    let next = work_of(&world.ola, &world.app, "next");
    let sent = memory.read().context(&world.all, &first);
    memory.given(&first, &sent).unwrap();

    let later = memory_at(&path).with_clock(|| 3_000_000);
    assert!(later.change(|book, now| book.reaffirm(&other, &id, 1, now)).is_err());
    let saved = later.read();
    assert!(saved.review(saved.get(&id).unwrap(), 3_000_000).due);
    later.change(|book, now| book.reaffirm(&at, &id, 1, now)).unwrap();
    let reopened = memory_at(&path).read();
    let status = reopened.review(reopened.get(&id).unwrap(), 3_000_000);
    assert!(status.delivered && !status.due);
    assert_eq!(reopened.context(&world.all, &first).already, 1);
    assert_eq!(reopened.context(&world.all, &next).items, sent.items);
    assert!(reopened.context(&world.all, &work(&world, "third")).items.is_empty());

    later.change(|book, now| book.edit(&at, &id, 1, "Archive drafts", now)).unwrap();
    assert!(later.change(|book, now| book.reaffirm(&at, &id, 1, now)).is_err());
    let changed = later.read();
    assert!(!changed.review(changed.get(&id).unwrap(), 3_000_000).delivered);
    assert_eq!(changed.context(&world.all, &next).items[0].revision, 2);
    later.change(|book, now| book.undo(&at, &id, 2, now)).unwrap();
    let restored = later.read().context(&world.all, &next);
    assert_eq!(restored.items[0].revision, 3);
    later.change(|book, _| book.remove(&id, 3)).unwrap();
    later.given(&next, &restored).unwrap();
    assert!(later.change(|book, now| book.undo(&at, &id, 3, now)).is_err());
    assert!(memory_at(&path).read().context(&world.all, &next).items.is_empty());
}

#[test]
fn a_new_conversation_prefers_current_sibling_decisions_but_never_their_history() {
    use crate::assistant_memory::fixtures::{empty, source};
    let mut world = people();
    let thread = "migration-session";
    let origin = world.conversation_of_mira(thread, "work");
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let now = crate::manager_notes::now();
    let prior = book.save(&at, "Store timestamps in UTC", Some(source(thread)), now - 60).unwrap();
    let overdue = book.save(&at, "Retain the old schema", Some(source(thread)), 1).unwrap();
    let rule = book.save(&at, "Preserve audit logs", None, 2).unwrap();
    book.require(&at, &rule, 1, true, 3).unwrap();
    let proposed = book.put_forward(&at, "Remove audit logs", Some(source(thread)), now).unwrap();
    let mut unrelated = source(thread);
    unrelated.task = Some("unverified".into());
    let task = book.save(&at, "Export raw rows", Some(unrelated), now - 50).unwrap();
    for index in 0..MOST_CONTEXT_ITEMS {
        book.save(&at, &format!("field {index}"), None, now - 10).unwrap();
    }
    let next = work(&world, "");
    let selected = book.context(&world.all, &next);
    let has = |batch: &Context, id: &DecisionId| batch.items.iter().any(|item| &item.decision == id);
    assert!(has(&selected, &prior) && has(&selected, &rule));
    assert!(!has(&selected, &overdue) && !has(&selected, &proposed) && !has(&selected, &task));
    assert!(!selected.text.contains(thread));
    assert_eq!(selected.items.len(), MOST_CONTEXT_ITEMS);
    let same = Use { binding: Some(&origin), ..work(&world, origin.as_str()) };
    assert!(!has(&book.context(&world.all, &same), &prior));
    assert!(!has(&book.context(&world.all, &Use { account: "personal", ..next }), &prior));
    assert!(book.context(&world.all, &work_of(&world.ola, &world.app, "")).items.is_empty());
    book.reaffirm(&at, &overdue, 1, now).unwrap();
    assert!(has(&book.context(&world.all, &next), &overdue));
}

#[test]
fn a_cached_request_must_wait_for_the_original_project_to_return() {
    use crate::assistant_memory::fixtures::{on, source};
    use crate::assistant_memory::source::{Way, way};
    use crate::assistants::agent::Part;
    use crate::assistants::{boundary::grant, fixtures, snapshot::Snapshot};
    use std::fs;

    let home = crate::testkit::scratch::fresh("memory-root-return");
    let root = home.join("app");
    let moved = home.join("elsewhere").join("app");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(moved.parent().unwrap()).unwrap();
    let allowed = grant("", &root, 4).unwrap();
    let mut all: Snapshot = fixtures::empty();
    let owner = all.create(crate::assistants::record::Draft {
        allowed: vec![allowed.clone()], ..fixtures::personal("River")
    }, 5).unwrap();
    let at = crate::assistant_memory::scope::Anchor::check(&all, &owner, &allowed.project).unwrap();
    let file = place("root-return");
    let memory = memory_at(&file);
    let binding = all.bind(&owner, Part::Talks, &allowed.project, &on("work"), 6).unwrap();
    all.attach_conversation(&owner, &binding, "review").unwrap();
    let id = memory.change(|book, now| book.save(&at, "Preserve line endings", Some(source("review")), now)).unwrap();
    let who = work_of(&owner, &allowed.project, "build");
    let book = memory.read();
    let link = || way(&all, book.get(&id).unwrap(), "");
    assert!(matches!(link(), Way::Open { .. }));
    let ready = book.context(&all, &who);
    assert_eq!(ready.items.len(), 1);
    fs::rename(&root, &moved).unwrap();
    assert_eq!(link(), Way::NotYours);
    assert!(book.context(&all, &who).items.is_empty());
    let elsewhere = grant("", &moved, 6).unwrap();
    assert!(book.context(&all, &Use { project: &elsewhere.project, ..who }).items.is_empty());
    if allowed.folder.is_some() {
        fs::create_dir(&root).unwrap();
        assert!(memory_at(&file).read().context(&all, &who).items.is_empty());
        fs::remove_dir(&root).unwrap();
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&moved, &root).unwrap();
        assert!(book.context(&all, &who).items.is_empty());
        fs::remove_file(&root).unwrap();
    }
    fs::rename(&moved, &root).unwrap();
    assert!(matches!(link(), Way::Open { .. }));
    let reopened = memory_at(&file);
    assert_eq!(reopened.read().context(&all, &who), ready);
    reopened.given(&who, &ready).unwrap();
    assert_eq!(memory.read().context(&all, &who).already, 1);
}

#[test]
fn rejected_words_never_enter_the_file_or_replace_a_reviewed_revision() {
    use crate::assistant_memory::fixtures::source;
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let path = place("private-review");
    let memory = memory_at(&path);
    let unsafe_words = "Build offline\npassword=synthetic_sample";
    let mut from = source("build-discussion");
    from.title = format!("{} {unsafe_words}", "Summary ".repeat(8));
    let id = memory.change(|book, now| book.put_forward(&at, "Rotate credentials regularly", Some(from), now)).unwrap();
    let stored = std::fs::read(&path).unwrap();
    assert!(!stored.windows(b"synthetic_sample".len()).any(|bytes| bytes == b"synthetic_sample"));
    let who = work(&world, "build");
    assert!(memory.read().context(&world.all, &who).items.is_empty());
    let untrusted = source("password=synthetic_sample");
    assert!(memory.change(|book, now| book.save(&at, "Check dependencies", Some(untrusted), now)).is_err());
    assert!(memory.change(|book, now| book.save(&at, unsafe_words, None, now)).is_err());
    assert!(memory.change(|book, now| book.put_forward(&at, unsafe_words, None, now)).is_err());
    assert!(memory.change(|book, now| book.edit(&at, &id, 1, unsafe_words, now)).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), stored);

    let reopened = memory_at(&path);
    let saved = reopened.read();
    let origin = saved.get(&id).unwrap().source.as_ref().unwrap();
    assert!(origin.title.is_empty());
    assert_eq!(origin.thread, "build-discussion");
    reopened.change(|book, now| book.accept(&at, &id, 1, now)).unwrap();
    let sent = reopened.read().context(&world.all, &who);
    assert_eq!(sent.items.len(), 1);
    reopened.given(&who, &sent).unwrap();
    assert!(reopened.change(|book, now| book.edit(&at, &id, 2, unsafe_words, now)).is_err());
    assert!(memory.read().context(&world.all, &who).items.is_empty());
    memory.change(|book, now| book.edit(&at, &id, 2, "Build diagrams offline", now)).unwrap();
    let current = reopened.read();
    assert_eq!(current.context(&world.all, &who).items.len(), 1);
    assert!(current.context(&world.all, &work_of(&world.ola, &world.app, "build")).items.is_empty());
    assert_eq!(current.get(&id).unwrap().before.len(), 1);
}

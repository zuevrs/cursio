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

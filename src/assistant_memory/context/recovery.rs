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

use super::{read_journal, save_decision, topic::Panel};
use crate::assistant_memory::{Fault, file::place_in, store::Memory, journal::Groups, tidy::TidyDraft};
use crate::testkit::{assistant_memory::people, scratch::fresh};
use std::rc::Rc;

#[test]
fn only_the_displayed_draft_can_apply_and_a_changed_book_refuses_it() {
    let path = place_in(&fresh("notes-tidy"));
    let memory = Memory::at(path.clone());
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut groups = Groups::default();
    groups.names.insert("Release".into());
    memory.change(|book, _| {
        let now = 1000;
        book.save(&at, "Release locally", None, now)?;
        book.save(&at, "Release locally.", None, now - 1)?;
        book.set_groups(&world.mira, &Groups::default(), &groups, now)
    }).unwrap();
    let draft = Rc::new(TidyDraft::analyze(&memory.read(), at.clone(), groups.clone(), 1000, 30));
    let first = Panel::Tidy(draft.clone(), 0);
    assert_eq!(first.selection(&draft, 0, false), Some(vec![0]));
    assert!(first.selection(&draft, 0, true).is_none());
    assert!(first.selection(&Rc::new((*draft).clone()), 0, false).is_none());
    let last = Panel::Tidy(draft.clone(), 1);
    let selected = last.selection(&draft, 1, true).unwrap();
    assert_eq!(selected, [0, 1]);
    let apply = || memory.apply_tidy(&draft, &selected, |_| Ok((at.clone(), groups.clone())));
    apply().unwrap();
    assert_eq!(memory.read().all().iter().filter(|row| row.is_accepted()).count(), 1);
    assert!(matches!(apply(), Err(Fault::Stale { .. })));
    assert!(std::fs::read_dir(path.parent().unwrap()).unwrap().flatten()
        .any(|entry| entry.path().extension().is_some_and(|ext| ext == "salvage")));
}

#[test]
fn journal_is_scoped_and_restoring_requires_the_removed_words() {
    let path = place_in(&fresh("notes-journal"));
    let memory = Memory::at(path.clone());
    let world = people();
    let at = world.anchor(&world.ola, &world.app);
    let other = world.anchor(&world.ola, &world.other_app);
    let text = "Keep the local build";
    let key = memory.change(|book, now| book.save(&at, text, None, now)).unwrap();
    memory.change(|book, _| book.remove(&key, 1)).unwrap();
    let lines = read_journal(&path, &at).unwrap();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|line| !line.contains(text)));
    assert!(read_journal(&path, &other).unwrap().is_empty());
    let restore = |scope: &crate::assistant_memory::scope::Anchor, words: &str|
        memory.change(|book, now| save_decision(book, scope, words, true, now));
    assert!(restore(&other, text).is_err());
    assert!(restore(&at, "Other decision").is_err());
    assert!(memory.read().check_proposal(&world.ola, &world.app, text).is_err());
    restore(&at, text).unwrap();
    assert!(memory.read().check_proposal(&world.ola, &world.app, text).is_ok());
    assert!(restore(&at, text).is_err());
    assert_eq!(read_journal(&path, &at).unwrap().len(), 3);
}

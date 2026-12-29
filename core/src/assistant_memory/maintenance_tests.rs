use super::{Fault, fixtures::*, journal::Groups, record::State, tidy::{Action, TidyDraft}, topic_files::Document};

#[test]
fn explicit_removals_survive_restart_and_only_a_person_can_restore() {
    let path = place("suppression");
    let world = people();
    let at = world.anchor(&world.ola, &world.app);
    let away = world.anchor(&world.ola, &world.other_app);
    let peer = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let id = memory.change(|book, now| book.put_forward(&at, "Ship locally.", None, now)).unwrap();
    memory.change(|book, _| book.remove(&id, 1)).unwrap();
    let memory = memory_at(&path);
    let propose = |scope| memory.change(|book, now| book.put_forward(scope, "SHIP  locally", None, now));
    assert!(propose(&at).is_err());
    assert!(propose(&away).is_ok() && propose(&peer).is_ok());
    let saved = memory.change(|book, now| book.save(&at, "Ship locally", None, now)).unwrap();
    assert_eq!(propose(&at).unwrap(), saved);
    memory.change(|book, _| book.remove(&saved, 1)).unwrap();
    assert!(propose(&at).is_err());
    let book = memory.read();
    let journal = book.other["memory_journal"].as_array().unwrap();
    assert_eq!(journal.len(), 6);
    assert_eq!(journal.last().unwrap()["kind"], "remove");
    assert!(!format!("{journal:?}").contains("Ship locally"));
}

#[test]
fn reviewed_moves_publish_bound_documents_and_stale_drafts_are_salvaged() {
    let path = place("maintenance");
    let memory = memory_at(&path);
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut groups = Groups::default();
    groups.names.insert("Shipping".into());
    let id = memory.change(|book, now| {
        let id = book.save(&at, "Shipping requires a label", Some(source("private-thread")), now)?;
        book.save(&at, "Shipping requires a label.", None, now - 1)?;
        book.save(&at, "Port: 12", None, now - 2)?;
        book.save(&at, "Port: 14", None, now)?;
        book.save(&at, "Use caches", None, now - 5)?;
        book.save(&at, "Never use caches", None, now)?;
        book.set_groups(&world.mira, &Groups::default(), &groups, now)?;
        Ok(id)
    }).unwrap();
    let draft = TidyDraft::analyze(&memory.read(), at.clone(), groups.clone(), 100_000, 1);
    let actions = draft.review().map(|(_, action)| action).collect::<Vec<_>>();
    assert!(actions.iter().any(|a| matches!(a, Action::Move(_))));
    assert!(actions.iter().any(|a| matches!(a, Action::RetireDuplicate(_))));
    assert!(actions.iter().any(|a| matches!(a, Action::Conflict(_))));
    assert!(actions.iter().any(|a| matches!(a, Action::Superseded(_))));
    assert!(actions.contains(&&Action::Stale));
    let apply = || memory.apply_tidy(&draft, &(0..actions.len()).collect::<Vec<_>>(), |_| Ok((at.clone(), groups.clone())));
    apply().unwrap();
    let live = memory.read();
    let row = live.get(&id).unwrap();
    assert_eq!(live.all().len(), 6);
    assert_eq!(live.all().iter().filter(|row| row.state == State::Retired).count(), 1);
    let doc = Document::projection(&path, &world.mira, &world.app, "Shipping", &[(0, row)]).unwrap();
    let file = doc.location().unwrap();
    let markdown = std::fs::read_to_string(&file).unwrap();
    assert!(markdown.contains(id.as_str()) && markdown.contains(world.app.as_str()) && markdown.contains(world.mira.as_str()));
    assert!(!markdown.contains("private-thread"));
    assert_eq!(doc.block(0).unwrap(), row.text);
    for kind in ["move", "edit", "tidy"] {
        assert!(live.other["memory_journal"].as_array().unwrap().iter().any(|item| item["kind"] == kind));
    }
    memory.change(|book, now| book.edit(&at, &id, row.revision, "Shipping requires two labels", now)).unwrap();
    assert!(std::fs::read_to_string(file).unwrap().contains("two labels"));
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(apply(), Err(Fault::Stale { .. })));
    assert_eq!(before, std::fs::read(&path).unwrap());
    assert!(std::fs::read_dir(path.parent().unwrap()).unwrap().flatten()
        .any(|entry| entry.path().extension().is_some_and(|ext| ext == "salvage")));
}

#[test]
fn invalid_selection_cannot_commit_a_prefix_and_receipts_are_bounded() {
    let path = place("maintenance-rollback");
    let memory = memory_at(&path);
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    memory.change(|book, now| {
        for n in 0..600 { book.append(serde_json::json!({"n":n}), now)?; }
        book.save(&at, "Check labels", None, now)
    }).unwrap();
    let book = memory.read();
    assert_eq!(book.other["memory_journal"].as_array().unwrap().len(), 512);
    let draft = TidyDraft::analyze(&book, at.clone(), Groups::default(), 100_000, 1);
    let before = std::fs::read(&path).unwrap();
    assert!(memory.apply_tidy(&draft, &[0, 3], |_| Ok((at, Groups::default()))).is_err());
    assert_eq!(before, std::fs::read(path).unwrap());
}

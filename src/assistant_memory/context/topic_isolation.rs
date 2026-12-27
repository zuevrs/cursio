use super::topics::read;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistant_memory::fixtures::{memory_at, place as file_of, project, source};
use crate::assistant_memory::keeper::Decided;
use crate::assistant_memory::scope::Anchor;
use crate::assistants::fixtures::{allowed, personal, place, store_at};
use crate::assistants::record::Draft;

#[test]
fn the_same_label_never_reads_another_bots_project_or_pending_words() {
    let store = store_at(&place("topic-directory"));
    let file = file_of("topic-delegation");
    let memory = memory_at(&file);
    let make = |name: &str| store.create(Draft {
        allowed: vec![allowed("/work/atlas"), allowed("/work/archive/atlas")],
        ..personal(name)
    }).unwrap();
    let first = make("Lin");
    let second = make("Eli");
    let app = project("/work/atlas");
    let other = project("/work/archive/atlas");
    let snapshot = store.read();
    let mut keys = std::collections::BTreeSet::new();
    for owner in [&first, &second] {
        for scope in [&app, &other] {
            let at = Anchor::check(&snapshot, owner, scope).unwrap();
            let words = format!("Use folder {}", keys.len());
            let id = memory.change(|book, now| book.save(&at, &words, None, now)).unwrap();
            keys.insert(id.to_string());
            let draft = memory.change(|book, now| book.put_forward(&at, "Pending", Some(source("work")), now)).unwrap();
            keys.insert(draft.to_string());
            memory.change(|book, now| book.save(&at, "Separate decision", None, now)).unwrap();
        }
    }

    let inspect = |owner: &AssistantId, scope: &ProjectId| {
        let keeper = Decided::new(memory_at(&file), store.clone());
        read(&keeper, owner, scope, || Ok(|id: &str| keys.contains(id).then(|| "Build".to_owned()))).unwrap()
    };
    for owner in [&first, &second] {
        for scope in [&app, &other] {
            let one = inspect(owner, scope);
            assert_eq!(one.topics.len(), 1);
            let topic = &one.topics[0];
            assert_eq!(topic.members.len(), 1);
            let selected: Vec<_> = one.rows.iter().filter(|row| topic.members.contains(&(row.id.clone(), row.revision))).collect();
            let expected = memory.read();
            let live = expected.of(owner, scope).find(|row| keys.contains(row.id.as_str()) && row.is_accepted()).unwrap();
            assert_eq!(selected.len(), 1);
            assert_eq!(selected[0].text, live.text);
            assert_eq!(inspect(owner, scope).topics, one.topics);
        }
    }
    let before = inspect(&first, &app);
    let book = memory.read();
    let current = book.of(&first, &app).find(|row| keys.contains(row.id.as_str()) && row.is_accepted()).unwrap();
    let anchor = Anchor::check(&snapshot, &first, &app).unwrap();
    memory.change(|book, now| book.edit(&anchor, &current.id, current.revision, "Keep source paths", now)).unwrap();
    let revised = inspect(&first, &app);
    assert_ne!(before.topics, revised.topics);
    assert!(revised.rows.iter().any(|row| row.text == "Keep source paths"));
    let revision = memory.read().get(&current.id).unwrap().revision;
    memory.change(|book, _| book.remove(&current.id, revision)).unwrap();
    assert!(inspect(&first, &app).topics.is_empty());
    assert_eq!(inspect(&second, &app).topics.len(), 1);
    assert_eq!(inspect(&first, &other).topics.len(), 1);
}

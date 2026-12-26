use super::*;
use crate::assistant_memory::store::Memory;
use crate::testkit::assistants as fixtures;

#[test]
fn confirmation_cannot_remove_a_different_revision_or_a_neighbour() {
    let mut snapshot = fixtures::empty();
    let draft = fixtures::of_project("Mira", "/work/example");
    let project = draft.allowed[0].project.clone();
    let id = snapshot.create(draft, 1).unwrap();
    let at = Anchor::check(&snapshot, &id, &project).unwrap();
    let other = snapshot.create(fixtures::of_project("Pip", "/work/other"), 1).unwrap();
    let elsewhere = Anchor::check(&snapshot, &other, &snapshot.get(&other).unwrap().allowed[0].project).unwrap();
    let memory = Memory::at(fixtures::place("review-exact"));
    let key = memory.change(|book, _| book.save(&at, "Use a local build", None, 1)).unwrap();
    let next = memory.change(|book, _| book.save(&at, "Keep test data separate", None, 1)).unwrap();
    let proposed = memory.change(|book, _| book.put_forward(&at, "Run all jobs", None, 1)).unwrap();
    memory.change(|book, _| book.save(&elsewhere, "Use a local build", None, 1)).unwrap();
    let prefs = Preferences { days: 5, kept: BTreeMap::new() };
    let before = memory.read();
    assert_eq!(candidates(&before, &at, &prefs, 6 * age::DAY).len(), 2);
    let shown = before.get(&key).unwrap();
    let mut kept = prefs.clone();
    kept.kept.insert(receipt(shown), (shown.made, 2));
    let pending = candidates(&before, &at, &kept, 6 * age::DAY);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].note.id, next);
    assert!(pending[0].on_overview && pending[0].due);
    let mut pinned_copy = shown.clone();
    pinned_copy.other.insert("pinned".to_string(), serde_json::Value::Bool(true));
    assert!(pinned(&pinned_copy));
    assert!(memory.change(|book, _| forget_confirmed(book, &at, shown, false)).is_err());
    assert!(memory.change(|book, _| forget_confirmed(book, &elsewhere, shown, true)).is_err());
    assert!(memory.change(|book, _| forget_confirmed(book, &at, before.get(&proposed).unwrap(), true)).is_err());
    memory.change(|book, _| book.edit(&at, &key, shown.revision, "Build locally first", 2)).unwrap();
    assert!(memory.change(|book, _| forget_confirmed(book, &at, shown, true)).is_err());
    let latest = memory.read();
    assert!(candidates(&latest, &at, &kept, 6 * age::DAY).iter().any(|row| row.note.id == key && row.due));
    memory.change(|book, _| forget_confirmed(book, &at, latest.get(&key).unwrap(), true)).unwrap();
    let after = memory.read();
    assert!(after.get(&key).is_none());
    assert_eq!(after.get(&next), before.get(&next));
    assert_eq!(after.get(&proposed), before.get(&proposed));
    assert_eq!(after.of(&other, elsewhere.project()).count(), 1);
    snapshot.archive(&id, snapshot.get(&id).unwrap().revision, 3).unwrap();
    assert!(Anchor::check(&snapshot, &id, &project).is_err());
}

#[test]
fn two_assistants_and_a_stale_settings_card() {
    let folder = fixtures::place("review-age");
    let a = folder.with_file_name("a.json");
    let b = folder.with_file_name("b.json");
    let initial = Preferences::read(&a).unwrap();
    let mut never = initial.clone();
    never.days = 0;
    initial.replace(&a, &never).unwrap();
    assert_eq!(Preferences::read(&a).unwrap().days, 0);
    assert_eq!(Preferences::read(&b).unwrap().days, 5);
    assert!(initial.replace(&a, &initial).is_err());
    assert_eq!(Preferences::read(&a).unwrap().days, 0);
}

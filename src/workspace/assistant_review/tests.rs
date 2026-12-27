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
    let prefs = Preferences { intervals: Default::default(), retention: Default::default(), delays: Default::default(), weekly: Default::default(), projects: BTreeMap::new(), scans: BTreeMap::new(), days: 5, kept: BTreeMap::new() };
    let before = memory.read();
    assert_eq!(candidates(&before, &at, &prefs, 6 * age::DAY).len(), 2);
    let shown = before.get(&key).unwrap();
    let mut kept = prefs.clone();
    kept.kept.insert(receipt(shown), (shown.made, 2));
    let pending = candidates(&before, &at, &kept, 6 * age::DAY);
    let all = classify(before.of(at.assistant(), at.project()).collect(), &at, &kept, 6 * age::DAY, true);
    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|row| row.note.id == key && row.reviewed && !row.due));
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].note.id, next);
    assert!(pending[0].on_overview && pending[0].due);
    let mut pinned_copy = shown.clone();
    pinned_copy.other.insert("pinned".to_string(), serde_json::Value::Bool(true));
    assert!(pinned(&pinned_copy));
    assert!(!flaggable(&pinned_copy));
    let mut mandatory = shown.clone();
    mandatory.required = true;
    assert!(!flaggable(&mandatory));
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

#[test]
fn daily_restart_edit_and_interrupted_commit() {
    let mut snapshot = fixtures::empty();
    let draft = fixtures::of_project("Mira", "/work/example");
    let project = draft.allowed[0].project.clone();
    let id = snapshot.create(draft, 1).unwrap();
    let at = Anchor::check(&snapshot, &id, &project).unwrap();
    let memory = Memory::at(fixtures::place("daily-book"));
    let path = fixtures::place("daily-prefs");
    let key = memory.change(|book, _| book.save(&at, "Build locally", None, 1)).unwrap();
    let book = memory.read();
    let now = 6 * age::DAY;
    let off = Preferences::read(&path).unwrap();
    assert_eq!(off.scan(&path, &at, &book, now), Ok(false));
    let mut on = off.clone();
    on.configure(project.as_str(), true, 5);
    off.replace(&path, &on).unwrap();
    assert_eq!(on.scan(&path, &at, &book, now), Ok(true));
    let saved = Preferences::read(&path).unwrap();
    assert_eq!(saved.scans[project.as_str()].2, 1);
    assert_eq!(saved.scan(&path, &at, &memory.read(), now), Ok(false));
    assert_eq!(memory.read().get(&key), book.get(&key));
    memory.change(|copy, _| copy.edit(&at, &key, book.get(&key).unwrap().revision, "Build offline", now)).unwrap();
    let edited = memory.read();
    assert_eq!(saved.scan(&path, &at, &edited, now), Ok(true));
    let fresh = Preferences::read(&path).unwrap();
    assert_eq!(fresh.scans[project.as_str()].2, 0);
    assert_eq!(fresh.scan(&path, &at, &edited, 1), Ok(true));
    assert_eq!(Preferences::read(&path).unwrap().scan(&path, &at, &edited, 2), Ok(false));
    // A worker that finishes after opt-out cannot restore its old consent.
    let queued = Preferences::read(&path).unwrap();
    let mut cancelled = queued.clone();
    cancelled.configure(project.as_str(), false, 5);
    queued.replace(&path, &cancelled).unwrap();
    assert_eq!(queued.scan(&path, &at, &edited, 2 * age::DAY), Err(()));
    assert_eq!(cancelled.scan(&path, &at, &edited, 2 * age::DAY), Ok(false));
    assert_eq!(memory.read().get(&key), edited.get(&key));
    cancelled.replace(&path, &queued).unwrap();
    let separate = fixtures::place("daily-other");
    assert!(!Preferences::read(&separate).unwrap().setting(project.as_str()).0);
    assert!(Preferences::read(&separate).unwrap().scans.is_empty());
    let committed = std::fs::read(&path).unwrap();
    std::fs::write(path.with_extension("partial"), &committed[..committed.len()/2]).unwrap();
    assert_eq!(Preferences::read(&path).unwrap().scans[project.as_str()].0, 1);
    std::fs::write(&path, &committed[..committed.len()/2]).unwrap();
    assert!(Preferences::read(&path).is_err());
    assert!(fresh.replace(&path, &off).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), &committed[..committed.len()/2]);
}

#[test]
fn restored_window_reviews_only_consented_live_scopes_and_does_not_move_bad_data() {
    let store = crate::assistants::store::Store::at(fixtures::place("sweep-owners"));
    let memory = Memory::at(fixtures::place("sweep-book"));
    let folder = fixtures::place("sweep-settings");
    let mut keys = Vec::new();
    for (name, enabled) in [("Mira", true), ("Pip", true), ("Tia", false)] {
        let draft = fixtures::of_project(name, "/work/shared");
        let project = draft.allowed[0].project.clone();
        let id = store.create(draft).unwrap();
        let at = Anchor::check(&store.read(), &id, &project).unwrap();
        let path = folder.join(format!("{}.json", id.as_str()));
        let off = Preferences::read(&path).unwrap();
        let mut prefs = off.clone();
        prefs.configure(project.as_str(), enabled, if name == "Pip" { 0 } else { 5 });
        off.replace(&path, &prefs).unwrap();
        memory.change(|book, _| book.save(&at, "Keep builds local", None, 1)).unwrap();
        keys.push((id, path, project));
    }
    let now = 9 * age::DAY;
    let before = memory.inspect().revision();
    let pass = sweep::sweep_in(&store, &memory, now, &folder);
    assert_eq!(pass.len(), 2);
    for (path, old, new, _) in pass {
        old.replace(&path, &new).unwrap();
    }
    for (i, (_, path, project)) in keys.iter().enumerate() {
        let prefs = Preferences::read(path).unwrap();
        assert_eq!(prefs.scans.get(project.as_str()).map(|s| s.2), [Some(1), Some(0), None][i]);
    }
    assert!(sweep::sweep_in(&store, &memory, now, &folder).is_empty());
    let first = &keys[0].0;
    store.archive(first, store.read().get(first).unwrap().revision).unwrap();
    let wake = sweep::sweep_in(&store, &memory, now * 4, &folder);
    assert_eq!(wake.len(), 1);
    assert_eq!(wake[0].0, keys[1].1);
    assert_eq!(memory.inspect().revision(), before);
    let broken = fixtures::place("sweep-invalid");
    std::fs::create_dir_all(broken.parent().unwrap()).unwrap();
    std::fs::write(&broken, b"{").unwrap();
    let invalid = crate::assistants::store::Store::at(broken.clone());
    assert!(sweep::sweep_in(&invalid, &memory, now * 4, &folder).is_empty());
    assert_eq!(std::fs::read(broken).unwrap(), b"{");
}

#[test]
fn checked_versions_commit_together_after_reload_and_stay_local() {
    let mut snapshot = fixtures::empty();
    let draft = fixtures::of_project("Mira", "/work/example");
    let project = draft.allowed[0].project.clone();
    let id = snapshot.create(draft, 1).unwrap();
    let at = Anchor::check(&snapshot, &id, &project).unwrap();
    let neighbour = snapshot.create(fixtures::of_project("Pip", "/work/example"), 1).unwrap();
    let other = Anchor::check(&snapshot, &neighbour, &project).unwrap();
    let memory = Memory::at(fixtures::place("batch-book"));
    let path = fixtures::place("batch-prefs");
    let now = age::DAY * 10;
    let first = memory.change(|book, _| book.save(&at, "Build locally.", None, now)).unwrap();
    let peer = memory.change(|book, _| book.save(&at, "Build locally", None, now + 1)).unwrap();
    memory.change(|book, _| book.save(&at, "Run checks offline", None, 1)).unwrap();
    memory.change(|book, _| book.save(&other, "Build locally.", None, 1)).unwrap();
    memory.change(|book, _| book.save(&at, "Use temporary files", None, 1)).unwrap();
    let before = memory.inspect();
    let prefs = Preferences::read(&path).unwrap();
    let shown = candidates(&before, &at, &prefs, now);
    assert_eq!(shown.iter().filter(|row| row.due).count(), 3);
    assert_eq!(shown[0].note.id, first);
    let mut batch = batch::Batch::default();
    for i in 0..shown.len() { batch.toggle(&shown, i); }
    assert_eq!(batch.count(), 3);
    assert!(batch.submit(&shown, &before, &at, &prefs, &path, now).is_err());
    batch.confirming = true;
    assert!(batch.submit(&shown, &before, &other, &prefs, &path, now).is_err());
    memory.change(|book, _| book.edit(&at, &peer, before.get(&peer).unwrap().revision, "Use a sandbox", now)).unwrap();
    assert!(batch.submit(&shown, &memory.inspect(), &at, &prefs, &path, now).is_err());
    assert!(Preferences::read(&path).unwrap().kept.is_empty());
    let latest = memory.inspect();
    let retry = candidates(&latest, &at, &prefs, now);
    let mut checked = batch::Batch::default();
    checked.toggle(&retry, 0);
    checked.toggle(&retry, 1);
    checked.confirming = true;
    let mut racing = prefs.clone();
    racing.set_weekly(project.as_str(), true);
    prefs.replace(&path, &racing).unwrap();
    assert!(checked.submit(&retry, &latest, &at, &prefs, &path, now).is_err());
    assert!(Preferences::read(&path).unwrap().kept.is_empty());
    memory.change(|book, _| checked.submit(&retry, book, &at, &racing, &path, now)
        .map_err(|_| crate::assistant_memory::Fault::Stale { revision: 0 })).unwrap();
    let saved = Preferences::read(&path).unwrap();
    assert_eq!(saved.kept.len(), 2);
    assert!(saved.weekly.contains(project.as_str()));
    assert!(candidates(&memory.inspect(), &at, &saved, now).iter().all(|row| !row.due));
    assert_eq!(candidates(&memory.inspect(), &other, &saved, now).iter().filter(|row| row.due).count(), 1);
    assert_eq!(latest.revision(), memory.inspect().revision());
    assert_eq!(latest.all(), memory.inspect().all());
}

#[test]
fn same_words_for_another_recipient_do_not_trigger_a_check() {
    let mut snapshot = fixtures::empty();
    let draft = fixtures::of_project("Mira", "/work/example");
    let project = draft.allowed[0].project.clone();
    let id = snapshot.create(draft, 1).unwrap();
    let at = Anchor::check(&snapshot, &id, &project).unwrap();
    let memory = Memory::at(fixtures::place("batch-reach"));
    let key = memory.change(|book, _| book.save(&at, "Keep files local.", None, 1)).unwrap();
    memory.change(|book, _| book.save(&at, "Keep files local", None, 1)).unwrap();
    let before = memory.inspect();
    let prefs = Preferences::read(&fixtures::place("reach-prefs")).unwrap();
    assert_eq!(candidates(&before, &at, &prefs, 2).iter().filter(|row| row.due).count(), 1);
    let agent = Reach::Agent { agent: "local-test".into() };
    memory.change(|book, _| book.narrow(&at, &key, before.get(&key).unwrap().revision, agent, 2)).unwrap();
    assert!(candidates(&memory.inspect(), &at, &prefs, 2).iter().all(|row| !row.due && row.peer.is_none()));
}

#[test]
fn retirement_is_atomic_scoped_and_reversible_after_reopening_the_book() {
    let mut snapshot = fixtures::empty();
    let draft = fixtures::of_project("Rowan", "/work/review");
    let project = draft.allowed[0].project.clone();
    let id = snapshot.create(draft, 1).unwrap();
    let at = Anchor::check(&snapshot, &id, &project).unwrap();
    let neighbour = snapshot.create(fixtures::of_project("Kai", "/work/review"), 1).unwrap();
    let other = Anchor::check(&snapshot, &neighbour, &project).unwrap();
    let path = fixtures::place("retirement-restart");
    let memory = Memory::at(path.clone());
    let now = 15 * age::DAY;
    let prefs = Preferences::read(&fixtures::place("retirement-settings")).unwrap();
    let (old, copy, obsolete, protected, outside) = memory.change(|book, _| {
        let origin = crate::assistant_memory::record::Source {
            host: String::new(), agent: "local-test".into(), thread: "work-item".into(), message: Some(4),
            task: None, title: "Export review".into(), at: 1,
        };
        let old = book.save(&at, "Preserve output paths.", Some(origin), 1)?;
        let copy = book.save(&at, "Preserve output paths", None, 2)?;
        let obsolete = book.save(&at, "Cache intermediate exports", None, 3)?;
        let protected = book.save(&at, "Validate references", None, 4)?;
        book.require(&at, &protected, 1, true, 5)?;
        let outside = book.save(&other, "Preserve output paths.", None, 1)?;
        Ok((old, copy, obsolete, protected, outside))
    }).unwrap();
    let preview = |book: &Book| classify(book.of(at.assistant(), at.project()).collect(), &at, &prefs, now, true);
    let initial = memory.inspect();
    let rows = preview(&initial);
    let index = |id: &_| rows.iter().position(|row| &row.note.id == id).unwrap();
    let mut checked = batch::Batch::default();
    for key in [&old, &copy, &obsolete, &protected] { checked.toggle(&rows, index(key)); }
    assert!(!checked.contains(index(&protected)));
    checked.confirming = true;
    checked.retiring = true;
    assert!(retire::conflict(&checked, &rows));
    assert!(memory.change(|book, _| retire::apply(&checked, &rows, book, &at, &prefs, now)).is_err());
    checked.retiring = false;
    checked.confirming = false;
    checked.toggle(&rows, index(&copy));
    checked.retiring = true;
    checked.confirming = true;
    assert!(!retire::conflict(&checked, &rows));
    assert!(memory.change(|book, _| retire::apply(&checked, &rows, book, &other, &prefs, now)).is_err());
    let apply = |book: &mut Book| retire::apply(&checked, &rows, book, &at, &prefs, now);
    assert!(memory.change(|book, _| {
        apply(book)?;
        Err::<(), _>(crate::assistant_memory::Fault::Disk("interrupted".into()))
    }).is_err());
    assert_eq!(Memory::at(path.clone()).inspect().all(), initial.all());
    memory.change(|book, _| book.edit(&at, &copy, 1, "Preserve relative paths", now)).unwrap();
    assert!(memory.change(|book, _| apply(book)).is_err());
    let latest = memory.inspect();
    assert_eq!(latest.get(&old), initial.get(&old));
    assert_eq!(latest.get(&obsolete), initial.get(&obsolete));
    let fresh = preview(&latest);
    let mut retry = batch::Batch::default();
    for (i, row) in fresh.iter().enumerate() {
        if row.note.id == old || row.note.id == obsolete { retry.toggle(&fresh, i); }
    }
    retry.confirming = true;
    assert!(memory.change(|book, _| retire::apply(&retry, &fresh, book, &at, &prefs, now)).is_err());
    retry.retiring = true;
    memory.change(|book, _| retire::apply(&retry, &fresh, book, &at, &prefs, now)).unwrap();
    let reopened = Memory::at(path.clone());
    let inactive = reopened.inspect();
    assert_eq!(inactive.revision(), latest.revision() + 1);
    assert_eq!(retire::retired(&inactive, &at).len(), 2);
    assert!(retire::retired(&inactive, &other).is_empty());
    assert_eq!(inactive.get(&outside), initial.get(&outside));
    assert_eq!(inactive.get(&copy), latest.get(&copy));
    assert_eq!(inactive.get(&protected), initial.get(&protected));
    let saved = inactive.get(&old).unwrap();
    assert!(saved.source.is_some());
    let mut altered = saved.clone();
    altered.reach = Reach::Agent { agent: "local-test".into() };
    assert!(reopened.change(|book, _| retire::restore(book, &at, &altered, true, now)).is_err());
    let mut pinned = saved.clone();
    pinned.other.insert("pinned".into(), serde_json::Value::String("no".into()));
    assert!(reopened.change(|book, _| retire::restore(book, &at, &pinned, true, now)).is_err());
    assert!(!saved.is_accepted());
    assert!(reopened.change(|book, _| retire::restore(book, &other, saved, true, now)).is_err());
    assert!(reopened.change(|book, _| retire::restore(book, &at, saved, false, now)).is_err());
    reopened.change(|book, _| retire::restore(book, &at, saved, true, now)).unwrap();
    assert!(reopened.change(|book, _| retire::restore(book, &at, saved, true, now)).is_err());
    let restored = Memory::at(path).inspect();
    let mut expected = initial.get(&old).unwrap().clone();
    expected.revision += 2;
    expected.changed = now;
    assert_eq!(restored.get(&old), Some(&expected));
    assert_eq!(retire::retired(&restored, &at), [inactive.get(&obsolete).unwrap().clone()]);
}

#[test]
fn a_neighbour_edit_cannot_postpone_a_weekly_review_or_supply_a_comparison() {
    let mut snapshot = fixtures::empty();
    let mut draft = fixtures::personal("Dana");
    draft.allowed.extend(fixtures::of_project("Dana", "/work/source").allowed);
    draft.allowed.extend(fixtures::of_project("Dana", "/work/output").allowed);
    let first = draft.allowed[0].project.clone();
    let second = draft.allowed[1].project.clone();
    let owner = snapshot.create(draft, 1).unwrap();
    let here = Anchor::check(&snapshot, &owner, &first).unwrap();
    let there = Anchor::check(&snapshot, &owner, &second).unwrap();
    let memory = Memory::at(fixtures::place("review-project-clock"));
    let prefs_path = fixtures::place("review-two-roots");
    let empty = Preferences::read(&prefs_path).unwrap();
    let mut prefs = empty.clone();
    prefs.configure(first.as_str(), true, 0);
    prefs.set_weekly(first.as_str(), true);
    empty.replace(&prefs_path, &prefs).unwrap();
    let now = age::DAY;
    memory.change(|book, _| book.save(&here, "Write logs to /archive", None, 1)).unwrap();
    assert_eq!(prefs.scan(&prefs_path, &here, &memory.inspect(), now), Ok(true));
    let saved = Preferences::read(&prefs_path).unwrap();
    memory.change(|book, _| book.save(&there, "Write logs to /scratch", None, 2)).unwrap();
    let book = memory.inspect();
    assert_eq!(saved.scan(&prefs_path, &here, &book, now + 1), Ok(false));
    assert!(classify(book.all().iter().collect(), &here, &saved, now, true).iter().all(|row| row.peer.is_none()));
    memory.change(|book, _| book.save(&here, "Write logs to /scratch", None, 3)).unwrap();
    assert_eq!(saved.scan(&prefs_path, &here, &memory.inspect(), now + 2), Ok(true));
    let after = Preferences::read(&prefs_path).unwrap();
    assert_eq!(after.scans[first.as_str()].2, 1);
    assert!(!after.scans.contains_key(second.as_str()));
}

#[test]
fn proposals_share_the_schedule_but_never_join_a_retirement_batch() {
    let mut snapshot = fixtures::empty();
    let draft = fixtures::of_project("Rowan", "/work/atlas");
    let project = draft.allowed[0].project.clone();
    let owner = snapshot.create(draft, 1).unwrap();
    let neighbor = snapshot.create(fixtures::of_project("Uma", "/work/atlas"), 1).unwrap();
    let at = Anchor::check(&snapshot, &owner, &project).unwrap();
    let other = Anchor::check(&snapshot, &neighbor, &project).unwrap();
    let path = fixtures::place("offer-settings");
    let memory = Memory::at(fixtures::place("offer-notes"));
    let key = memory.change(|book, _| book.put_forward(&at, "Store traces locally", None, 41)).unwrap();
    let second = memory.change(|book, _| book.put_forward(&at, "Limit image exports", None, 43)).unwrap();
    let foreign = memory.change(|book, _| book.put_forward(&other, "Limit image exports", None, 43)).unwrap();
    let start = 10 * age::DAY;
    let off = Preferences::read(&path).unwrap();
    let mut on = off.clone();
    on.configure(project.as_str(), true, 5);
    on.set_weekly(project.as_str(), true);
    off.replace(&path, &on).unwrap();
    let before = memory.read();
    assert!(candidates(&before, &at, &on, start).is_empty());
    assert_eq!(on.scan(&path, &at, &before, start), Ok(true));
    let fresh = Preferences::read(&path).unwrap();
    assert_eq!(fresh.scans[project.as_str()].2, 2);
    let shown = before.get(&key).unwrap();
    assert!(memory.change(|book, _| resolve_offer(book, &snapshot, &other, shown, Action::Reject(0), &fresh, &path, start)).is_err());
    memory.change(|book, _| resolve_offer(book, &snapshot, &at, shown, Action::DelayOffer(0), &fresh, &path, start)).unwrap();
    assert!(fresh.defer(&path, shown, start + 1).is_err());
    let saved = Preferences::read(&path).unwrap();
    assert_eq!(saved.scan(&path, &at, &memory.read(), start), Ok(true));
    let reopened = Preferences::read(&path).unwrap();
    assert_eq!(reopened.scans[project.as_str()].2, 1);
    assert_eq!(reopened.scan(&path, &at, &memory.read(), start + age::DAY - 1), Ok(false));
    assert_eq!(reopened.scan(&path, &at, &memory.read(), start + age::DAY), Ok(true));
    let ready = Preferences::read(&path).unwrap();
    assert_eq!(ready.scans[project.as_str()].2, 2);
    assert_eq!(memory.read().get(&key), Some(shown));
    memory.change(|book, _| resolve_offer(book, &snapshot, &at, shown, Action::Reject(0), &ready, &path, start + age::DAY)).unwrap();
    assert!(memory.change(|book, _| resolve_offer(book, &snapshot, &at, shown, Action::Reject(0), &ready, &path, start)).is_err());
    let after = memory.read();
    assert!(after.get(&key).is_none());
    assert_eq!(after.get(&foreign), before.get(&foreign));
    assert_eq!(after.get(&second), before.get(&second));
    let mut tampered = after.get(&second).unwrap().clone();
    tampered.text.push_str(" with unrelated additions");
    assert!(memory.change(|book, _| resolve_offer(book, &snapshot, &at, &tampered, Action::Accept(1), &ready, &path, start)).is_err());
    assert_eq!(memory.read().get(&second), before.get(&second));
}

#[test]
fn unknown_schedule_fields_survive_a_failed_scan_and_manual_recovery() {
    let path = fixtures::place("review-edited-preferences");
    let prefs = Preferences::read(&path).unwrap();
    prefs.replace(&path, &prefs).unwrap();
    let original = std::fs::read(&path).unwrap();
    let mut edited: serde_json::Value = serde_json::from_slice(&original).unwrap();
    edited["another_editor"] = serde_json::Value::Bool(true);
    let bytes = serde_json::to_vec(&edited).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    assert!(prefs.replace(&path, &Preferences::default()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::write(&path, original).unwrap();
    assert!(prefs.replace(&path, &prefs).is_ok());
}

#[test]
fn offer_approval_checks_the_original_session_and_only_live_versions_reach_work() {
    use crate::testkit::assistant_memory::{people, source, work, work_of};
    let mut world = people();
    let binding = world.conversation_of_mira("origin", "work");
    world.all.attach_task(&world.mira, &binding, "pending", None, 6).unwrap();
    let at = world.anchor(&world.mira, &world.app);
    let memory = Memory::at(fixtures::place("review-source"));
    let sibling = world.all.bind(&world.ola, crate::assistants::agent::Part::Talks, &world.other_app,
        &crate::testkit::assistant_memory::on("work"), 8).unwrap();
    world.all.attach_conversation(&world.ola, &sibling, "restricted").unwrap();
    world.all.attach_task(&world.ola, &sibling, "running", Some("private-child"), 9).unwrap();
    for thread in ["origin", "restricted", "private-child"] {
        let from = crate::assistant_memory::record::Source { task: Some("pending".into()), ..source(thread) };
        assert_eq!(crate::assistant_memory::source::way_of(&world.all, &world.mira, Some(&from), ""),
            crate::assistant_memory::source::Way::NotYours);
    }
    let from = crate::assistant_memory::record::Source { task: Some("pending".into()), ..source("origin") };
    let id = memory.change(|book, now| book.put_forward(&at, "Archive audit summaries", Some(from), now)).unwrap();
    let shown = memory.read().get(&id).unwrap().clone();
    assert!(memory.change(|book, now| accept_offer(book, &at, &shown, &world.all, now)).is_err());
    let first = work(&world, "initial");
    assert!(memory.read().context(&world.all, &first).items.is_empty());
    memory.change(|book, _| book.remove(&id, shown.revision)).unwrap();

    let propose = |book: &mut Book, now| crate::assistant_memory::source::propose_reply(
        book, &at, "Group traces by date", source("origin"), now, &"ad".repeat(32), &"1c".repeat(32));
    let id = memory.change(propose).unwrap();
    assert!(memory.change(propose).is_err());
    assert!(memory.read().context(&world.all, &first).items.is_empty());
    let shown = memory.read().get(&id).unwrap().clone();
    assert!(approval::current_offer(&memory.read(), &at, &shown));
    assert!(approval::available_origin(&world.all, &shown));
    let mut edited = memory.read();
    edited.edit(&at, &id, shown.revision, "Group traces by component", 22).unwrap();
    assert!(!approval::current_offer(&edited, &at, &shown));
    assert!(accept_offer(&mut edited, &at, &shown, &world.all, 23).is_err());
    let refreshed = edited.get(&id).unwrap().clone();
    assert!(!refreshed.is_accepted());
    assert_eq!(refreshed.source, shown.source);
    assert!(approval::current_offer(&edited, &at, &refreshed));
    accept_offer(&mut edited, &at, &refreshed, &world.all, 24).unwrap();
    assert!(edited.get(&id).unwrap().is_accepted());
    let wrong = world.anchor(&world.ola, &world.other_app);
    assert!(memory.change(|book, now| accept_offer(book, &wrong, &shown, &world.all, now)).is_err());
    let mut changed = shown.clone();
    changed.source.as_mut().unwrap().message = Some(8);
    assert!(memory.change(|book, now| accept_offer(book, &at, &changed, &world.all, now)).is_err());
    let mut replaced = world.all.clone();
    replaced.bind(&world.mira, crate::assistants::agent::Part::Talks, &world.app,
        &crate::testkit::assistant_memory::on("alternate"), 12).unwrap();
    assert!(!approval::available_origin(&replaced, &shown));
    assert!(memory.change(|book, now| accept_offer(book, &at, &shown, &replaced, now)).is_err());
    assert_eq!(memory.read().get(&id), Some(&shown));
    memory.change(|book, now| accept_offer(book, &at, &shown, &world.all, now)).unwrap();
    assert!(memory.change(|book, now| accept_offer(book, &at, &shown, &world.all, now)).is_err());
    let accepted = memory.read().get(&id).unwrap().clone();
    assert!(matches!(crate::assistant_memory::source::fingerprints(&accepted), Ok(Some(_))));
    let sent = memory.read().context(&world.all, &first);
    assert_eq!(sent.items.len(), 1);
    memory.given(&first, &sent).unwrap();
    assert!(memory.read().context(&world.all, &first).items.is_empty());
    for (who, project) in [(&world.ola, &world.app), (&world.ola, &world.other_app)] {
        assert!(memory.read().context(&world.all, &work_of(who, project, "next")).items.is_empty());
    }
    memory.change(|book, now| book.edit(&at, &id, accepted.revision, "Group traces by region", now)).unwrap();
    let edited = memory.read().get(&id).unwrap().clone();
    assert_eq!(edited.before[0].text, accepted.text);
    assert!(memory.change(|book, now| book.undo(&at, &id, accepted.revision, now)).is_err());
    memory.change(|book, now| book.undo(&at, &id, edited.revision, now)).unwrap();
    let current = memory.read().get(&id).unwrap().clone();
    assert_eq!((&current.text, &current.source), (&accepted.text, &accepted.source));
    memory.change(|book, now| book.set_retired(&at, &current, true, now)).unwrap();
    let next = work(&world, "next");
    assert!(memory.read().context(&world.all, &next).items.is_empty());
    let saved = memory.read().get(&id).unwrap().clone();
    assert!(memory.change(|book, now| retire::restore(book, &at, &saved, false, now)).is_err());
    memory.change(|book, now| retire::restore(book, &at, &saved, true, now)).unwrap();
    assert_eq!(memory.read().context(&world.all, &next).items[0].decision, id);
}

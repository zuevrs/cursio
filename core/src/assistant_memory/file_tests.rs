//! The file of the decisions: what is written is what is read back, after a restart and when two windows write at once, and what could not be read is never lost.

use super::Fault;
use super::file::{self, Doc, Found};
use super::fixtures::{memory_at, people, place, source, work};
use serde_json::{Value, json};

fn read_json(path: &std::path::Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn what_was_written_is_read_back_by_a_handle_that_never_saw_it_as_after_a_restart() {
    let path = place("restart");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Keep the ZIP", Some(source("conv-a")), now)).unwrap();
    let proposal = memory.change(|book, now| book.put_forward(&at, "Use tabs", None, now)).unwrap();

    let again = memory_at(&path).read();
    assert_eq!(again.found(), &Found::Read);
    assert_eq!(again.revision(), 2, "each write is counted");
    let one = again.get(&id).unwrap();
    assert_eq!((one.text.as_str(), &one.owner, &one.project, one.made, one.revision), ("Keep the ZIP", &world.mira, &world.app, 1_000, 1));
    assert_eq!(one.source.as_ref().map(|from| (from.thread.as_str(), from.message)), Some(("conv-a", Some(3))));
    assert_eq!(again.get(&proposal).unwrap().state, super::record::State::Proposed, "a proposal is still one, and still waits, after a restart");
    let told = again.context(&world.all, &work(&world, "task-1"));
    assert!(told.text.contains("ZIP") && !told.text.contains("tabs"));
}

#[test]
fn a_change_that_a_rule_refuses_or_that_changes_nothing_writes_nothing() {
    let path = place("nothing");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    assert!(memory.change(|book, now| book.save(&at, "", None, now)).is_err());
    assert!(!path.exists(), "a refusal makes no file");

    memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();
    let before = std::fs::read(&path).unwrap();
    memory.change(|book, now| book.save(&at, "  keep the zip ", None, now)).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before, "the same words again write nothing, not even a new revision");

    let refused: Result<(), Fault> = memory.change(|book, now| {
        book.save(&at, "Run the checks first", None, now)?;
        Err(Fault::Wider)
    });
    assert_eq!(refused, Err(Fault::Wider));
    assert_eq!(std::fs::read(&path).unwrap(), before, "what was done to the copy before the refusal is not written");
}

#[test]
fn a_window_that_was_opened_before_another_changed_a_decision_is_refused_and_nothing_is_lost() {
    let path = place("stale");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();
    let seen_by_both = memory.read().get(&id).unwrap().revision;

    memory.change(|book, now| book.edit(&at, &id, seen_by_both, "Keep the ZIP and the checksum", now)).unwrap();
    let late = memory.change(|book, now| book.edit(&at, &id, seen_by_both, "Keep nothing", now));
    assert_eq!(late, Err(Fault::Stale { revision: seen_by_both + 1 }));
    let late_remove = memory.change(|book, _| book.remove(&id, seen_by_both).map(|_| ()));
    assert_eq!(late_remove, Err(Fault::Stale { revision: seen_by_both + 1 }));
    assert_eq!(memory.read().get(&id).unwrap().text, "Keep the ZIP and the checksum", "the first window's change is the one that stands");
}

#[test]
fn keys_and_rows_this_build_does_not_know_are_written_back_as_they_were() {
    let path = place("unknown");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let id = memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();

    let mut value = read_json(&path);
    value["theme"] = json!("later");
    value["decisions"][0]["pinned"] = json!(true);
    value["decisions"].as_array_mut().unwrap().push(json!({"id": "not-an-id", "text": "from somewhere else"}));
    value["marks"].as_array_mut().unwrap().push(json!({"what": "no mark"}));
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();

    let book = memory.read();
    assert_eq!((book.all().len(), book.unread().len()), (1, 2), "what cannot be read is not used");
    memory.change(|book, now| book.save(&at, "Run the checks first", None, now)).unwrap();
    let after = read_json(&path);
    assert_eq!(after["theme"], "later");
    assert!(after["decisions"].as_array().unwrap().iter().any(|row| row["id"] == id.as_str() && row["pinned"] == true), "{after}");
    let kept: Vec<&Value> = after["unread"].as_array().unwrap().iter().collect();
    assert_eq!(kept.len(), 2, "both unread rows are kept as they were: {after}");
    assert!(kept.contains(&&json!({"id": "not-an-id", "text": "from somewhere else"})));
}

#[test]
fn a_file_of_a_newer_build_is_left_exactly_as_it_is() {
    let path = place("newer");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = r#"{"version": 9, "decisions": [{"anything": 1}]}"#;
    std::fs::write(&path, text).unwrap();
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let book = memory.read();
    assert_eq!((book.found(), book.all().len()), (&Found::Newer(9), 0));
    assert_eq!(memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)), Err(Fault::Newer(9)));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "a newer build's decisions are there when it is back");
}

#[test]
fn a_file_that_is_no_file_of_ours_is_kept_beside_itself_and_the_list_starts_empty() {
    let path = place("alien");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "these are my notes, not JSON").unwrap();
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let book = memory.read();
    let Found::SetAside(kept) = book.found().clone() else { panic!("{:?}", book.found()) };
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "these are my notes, not JSON");
    assert!(!path.exists());
    memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();
    assert_eq!(memory.read().all().len(), 1);
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "these are my notes, not JSON", "and the notes are still there");
}

#[test]
fn a_file_that_is_too_big_is_set_aside_and_a_write_that_would_be_too_big_is_refused() {
    let path = place("big");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"{"version":1,"decisions":[],"padding":"0123456789012345678901234567890123456789"}"#).unwrap();
    assert!(matches!(file::load_with(&path, 50).found, Found::SetAside(_)), "a file past what is read is set aside and never cut");

    let elsewhere = place("big-write");
    assert_eq!(file::save_with(&elsewhere, &Doc::empty(), 10), Err(Fault::TooBig));
    assert!(!elsewhere.exists(), "a write that is too big leaves nothing");
}

#[test]
fn workers_that_change_the_file_at_the_same_moment_lose_none_of_their_changes() {
    let path = place("together");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    std::thread::scope(|scope| {
        for number in 0..6 {
            let (path, at) = (&path, &at);
            scope.spawn(move || memory_at(path).change(|book, now| book.save(at, &format!("decision {number}"), None, now)).unwrap());
        }
    });
    let book = memory_at(&path).read();
    assert_eq!((book.all().len(), book.revision()), (6, 6));
}

#[test]
fn two_conversations_that_are_told_the_words_at_one_moment_are_both_marked() {
    let path = place("marks");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();
    let told = memory.read().context(&world.all, &work(&world, "bind-a"));
    assert_eq!(told.items.len(), 1);
    std::thread::scope(|scope| {
        for key in ["bind-a", "task-b"] {
            let (memory, world, told) = (&memory, &world, &told);
            scope.spawn(move || memory.given(&work(world, key), told).unwrap());
        }
    });
    for key in ["bind-a", "task-b"] {
        let after = memory.read().context(&world.all, &work(&world, key));
        assert_eq!((after.items.len(), after.already), (0, 1), "{key} was told, and is not told again");
    }
    assert_eq!(memory.read().context(&world.all, &work(&world, "task-c")).items.len(), 1, "other work still is");
}

#[test]
fn the_stamp_of_the_file_is_none_until_it_is_written_and_moves_with_each_change() {
    let path = place("stamp");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    assert_eq!(memory.stamp(), None, "a file that is not there has no stamp");
    let id = memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();
    let first = memory.stamp().expect("the file is there now");
    assert_eq!(memory.stamp(), Some(first), "a look changes nothing");
    memory.change(|book, now| book.save(&at, "Keep the ZIP and say so in the title", None, now)).unwrap();
    let second = memory.stamp().expect("still there");
    assert_ne!(second, first, "a longer file is another stamp, whatever the clock of the disk says");
    memory.change(|book, _| book.remove(&id, 1).map(|_| ())).unwrap();
    assert_ne!(memory.stamp(), Some(second), "and so is one that a decision was taken out of");
}

#[test]
fn a_correction_keeps_the_source_and_undo_cannot_duplicate_a_newer_decision() {
    let path = place("source-correction");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let from = source("conv-a");
    let id = memory.change(|book, now| book.save(&at, "Use tabs", Some(from.clone()), now)).unwrap();
    memory.change(|book, now| book.edit(&at, &id, 1, "Use spaces", now)).unwrap();
    assert_eq!(memory_at(&path).read().get(&id).unwrap().source.as_ref(), Some(&from));
    let other = memory.change(|book, now| book.save(&at, "use  TABS", None, now)).unwrap();
    assert!(matches!(memory.change(|book, now| book.undo(&at, &id, 2, now)), Err(Fault::Text(_))));
    assert_eq!(memory.read().get(&id).unwrap().revision, 2);
    memory.change(|book, _| book.remove(&other, 1)).unwrap();
    memory.change(|book, now| book.undo(&at, &id, 2, now)).unwrap();
    let again = memory_at(&path).read();
    let one = again.get(&id).unwrap();
    assert_eq!((&one.source, one.text.as_str()), (&Some(from), "Use tabs"));
    assert!(again.get(&other).is_none());
}

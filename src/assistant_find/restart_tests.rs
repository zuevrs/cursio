//! What comes back after Cursio is started again: the tasks from their file, the history from the index that was kept, and the same leave to look.

use super::fixtures::*;
use crate::task_find::hit::Source;
use crate::session_index::{Index, Who};
use crate::sessions::Product;

#[test]
fn tasks_and_history_come_back_from_their_files_and_find_the_same() {
    let mut world = World::new("restart-same");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Review the parser").child("thr-1"));
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Review the parser."), (Who::Agent, "A race in the tokenizer cache.")])]);
    let before = world.library_find("tokenizer", Some(&threads));
    assert_eq!(tasks_of(&before), vec![task.to_string()]);

    let kept = world.top.join("index.bin");
    threads.save(&kept).unwrap();
    drop(threads);
    // A new start: nothing of the old handles is used, every file is read again.
    let restored = Index::load(&kept, 1 << 30).expect("the index that was kept is read back");
    let after = world.library_find("tokenizer", Some(&restored));
    assert_eq!(before, after);
    let Source::Message(message) = &after.hits[0].source else { panic!("{:?}", after.hits[0].source) };
    assert_eq!((message.id.as_str(), message.nth), ("thr-1", 0));
}

#[test]
fn what_was_taken_back_before_a_restart_stays_taken_back_after_it() {
    let mut world = World::new("restart-revoked");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let mira = world.personal("Mira", &[&app, &lib]);
    world.add(Spec::new(&mira, &app).title("Check the parser"));
    let kept = world.add(Spec::new(&mira, &lib).title("Check the parser too"));
    let seen = world.assistant(&mira).revision;
    world.people().revoke_project(&mira, seen, &app.project).unwrap();
    // The window is gone and a new one is made: there is no list that it could still hold.
    let found = world.library_find("parser", None);
    assert_eq!(tasks_of(&found), vec![kept.to_string()]);
    // The same assistant is archived and the files are read by a new handle: nothing of it is shown.
    let seen = world.assistant(&mira).revision;
    world.people().archive(&mira, seen).unwrap();
    assert!(world.library_find("parser", None).hits.is_empty());
}

#[test]
fn a_tasks_file_that_a_newer_build_wrote_is_left_alone_after_a_restart() {
    let mut world = World::new("restart-newer");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Check the parser"));
    let text = r#"{"version": 9999, "operations": []}"#;
    std::fs::write(&world.tasks_file, text).unwrap();
    assert!(world.find("parser").hits.is_empty());
    assert_eq!(std::fs::read_to_string(&world.tasks_file).unwrap(), text);
}

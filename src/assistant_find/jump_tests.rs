//! Where a row goes: the task is judged again first, and what it was made from is what it opens, or nothing.

use super::fixtures::*;
use crate::task_find::hit::{Gone, Hit, Source};
use crate::task_find::port::Tasks as _;
use crate::assistants::id::AssistantId;
use crate::session_index::{Index, Who};
use crate::sessions::Product;
use serde_json::json;

/// A world with one task that has a Thread in the index, and the hit that looks for what the Thread said.
fn scene(tag: &str) -> (World, AssistantId, Folder, Index, Hit) {
    let mut world = World::new(tag);
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Review the parser").child("thr-1"));
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Review the parser."), (Who::Agent, "A race in the tokenizer cache.")])]);
    let found = world.library_find("tokenizer", Some(&threads));
    let hit = found.hits[0].clone();
    (world, mira, app, threads, hit)
}

#[test]
fn same_name_and_session_do_not_redirect_a_stale_row() {
    let (mut world, first, app, _, hit) = scene("jump-collision");
    let other = world.of_project("Mira", &app);
    let library = world.library();
    for owner in [&other, &first, &other, &first] {
        world.edit(|rows| rows[0]["owner"] = json!(owner.as_str()));
        if owner == &first {
            assert_eq!(library.open(&hit), Ok(hit.source.clone()));
        } else {
            assert_eq!(library.open(&hit), Err(Gone::Closed));
        }
    }
}

#[test]
fn a_row_is_gone_to_the_message_it_was_made_from() {
    let (world, _, _, _, hit) = scene("jump-message");
    let source = world.library().open(&hit).unwrap();
    assert_eq!(source, hit.source);
    let Source::Message(message) = source else { panic!("a message") };
    assert_eq!((message.id.as_str(), message.nth), ("thr-1", 0));
}

#[test]
fn once_the_leave_to_look_has_gone_the_row_opens_nothing() {
    let (world, mira, _, _, hit) = scene("jump-revoked");
    let seen = world.assistant(&mira).revision;
    world.people().archive(&mira, seen).unwrap();
    assert_eq!(world.library().open(&hit), Err(Gone::Closed));
    // Brought back, the same row opens the same message again: it is the same decision undone.
    let seen = world.assistant(&mira).revision;
    world.people().restore(&mira, seen, None).unwrap();
    assert!(world.library().open(&hit).is_ok());
}

#[test]
fn a_row_of_a_project_that_was_taken_back_opens_nothing() {
    let (world, mira, app, _, hit) = scene("jump-project");
    let seen = world.assistant(&mira).revision;
    world.people().revoke_project(&mira, seen, &app.project).unwrap();
    assert_eq!(world.library().open(&hit), Err(Gone::Closed));
}

#[test]
fn a_row_of_an_account_that_is_another_now_opens_nothing() {
    let (world, _, _, _, hit) = scene("jump-account");
    world.ground.sign_in("claude", "private");
    // The agent that did the work is `claude` too: another account is another person's work.
    assert_eq!(world.library().open(&hit), Err(Gone::Closed));
}

#[test]
fn a_task_that_is_not_in_the_file_any_more_opens_nothing() {
    let (mut world, _, _, _, hit) = scene("jump-deleted");
    world.edit(|rows| rows.clear());
    assert_eq!(world.library().open(&hit), Err(Gone::Closed));
}

#[test]
fn the_thread_of_a_task_that_is_another_now_is_never_opened_in_its_place() {
    let (mut world, _, _, _, hit) = scene("jump-other-thread");
    world.edit(|rows| rows[0]["child"]["native"] = json!("thr-2"));
    assert_eq!(world.library().open(&hit), Err(Gone::NoThread));
}

#[test]
fn a_thread_whose_file_is_gone_is_not_gone_to() {
    let mut world = World::new("jump-file");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Review the parser").child("thr-1"));
    let file = world.top.join("thr-1.jsonl");
    // The index now verifies both the length and timestamp of the file that supplied the match.
    let record = thread_in(&world.top, Product::Claude, "thr-1", &[(Who::You, "Review the parser."), (Who::Agent, "A race in the tokenizer.")]);
    let threads = index(vec![record]);
    let hit = world.library_find("tokenizer", Some(&threads)).hits[0].clone();
    assert!(world.library().open(&hit).is_ok());
    std::fs::write(&file, b"{}\n{}").unwrap();
    assert_eq!(world.library().open(&hit), Err(Gone::NoThread));
    std::fs::remove_file(&file).unwrap();
    assert_eq!(world.library().open(&hit), Err(Gone::NoThread));
}

#[test]
fn a_task_without_a_thread_has_nowhere_to_go_and_one_that_began_since_goes_to_its_thread() {
    let mut world = World::new("jump-nowhere");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Plan the migration"));
    let hit = world.find("migration").hits[0].clone();
    assert_eq!(hit.source, Source::Nowhere);
    assert_eq!(world.library().open(&hit), Err(Gone::NoThread));
    // The task has begun a Thread since the row was made: that Thread is the task's, and it is what opens.
    world.edit(|rows| rows[0]["child"] = json!({ "native": "thr-9", "started": 1_001 }));
    let Ok(Source::Thread { product, id, .. }) = world.library().open(&hit) else { panic!("its Thread") };
    assert_eq!((product, id.as_str()), (Product::Claude, "thr-9"));
}

#[test]
fn a_task_of_another_computer_is_said_to_be_there() {
    let mut world = World::new("jump-far");
    let (far, project) = world.far("Remy", "laptop", "/srv/app");
    let somewhere = world.folder("somewhere");
    world.add(Spec::new(&far, &somewhere).far("laptop", &project, "/srv/app").title("Zebra census").child("remote-1"));
    let hit = world.find("zebra").hits[0].clone();
    assert_eq!(world.library().open(&hit), Err(Gone::Elsewhere("laptop".into())));
}

#[test]
fn files_that_cannot_be_read_are_said_so_and_open_nothing() {
    let (world, _, _, _, hit) = scene("jump-unreadable");
    std::fs::write(&world.tasks_file, br#"{"version": 9999, "operations": []}"#).unwrap();
    assert!(matches!(world.library().open(&hit), Err(Gone::Unreadable(_))));
}

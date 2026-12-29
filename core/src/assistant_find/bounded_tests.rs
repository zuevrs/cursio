//! What a look costs, and that it can be stopped: counted in what it reads, never in time, on a history that is far more than a person has.

use super::engine::Limits;
use super::fixtures::*;
use crate::task_find::hit::{Said, Source, Stopped};
use super::library::Library;
use crate::task_find::port::Tasks as _;
use crate::assistants::id::AssistantId;
use crate::assistant_tasks::id::OperationId;
use crate::session_index::{Index, Who};
use crate::sessions::Product;
use std::sync::atomic::AtomicBool;

/// `tasks` tasks of one assistant in one folder, each with a Thread of `messages` lines of which only the last says "zebra", the newest task last. Each task costs `messages + 2` to look through.
fn crowd(world: &mut World, mira: &AssistantId, app: &Folder, tasks: usize, messages: usize) -> (Index, Vec<OperationId>) {
    let mut threads = Vec::new();
    let mut ids = Vec::new();
    for number in 0..tasks {
        let native = format!("thr-{number}");
        ids.push(world.add(Spec::new(mira, app).title(&format!("Task number {number}")).child(&native).made(1_000 + number as u64)));
        let mut lines: Vec<(Who, String)> = (0..messages).map(|line| (if line == 0 { Who::You } else { Who::Agent }, format!("line {line} of thread {number} has nothing of interest"))).collect();
        lines.push((Who::Agent, "the zebra crossing is blocked".to_string()));
        let said: Vec<(Who, &str)> = lines.iter().map(|(who, text)| (*who, text.as_str())).collect();
        threads.push(thread(Product::Claude, &native, &said));
    }
    (index(threads), ids)
}

fn library(world: &World, limits: Limits) -> Library {
    Library::at(world.people(), world.tasks(), world.ground.clone()).limited(limits)
}

#[test]
fn a_big_history_is_read_up_to_the_limit_and_the_look_says_so() {
    let mut world = World::new("bound-big");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (threads, ids) = crowd(&mut world, &mira, &app, 160, 300);
    let limits = Limits { rows: 200, looked: 10_000 };
    let found = library(&world, limits).find("zebra", Some(&threads), &AtomicBool::new(false));
    assert_eq!(found.stopped, Some(Stopped::Budget));
    // It stops between tasks: at most one Thread past the limit.
    assert!(found.looked >= limits.looked && found.looked < limits.looked + 400, "{}", found.looked);
    assert!(!found.hits.is_empty() && found.hits.len() < ids.len());
    // What it read is the newest.
    assert_eq!(found.hits[0].task, ids.last().unwrap().to_string());
    assert!(found.hits.windows(2).all(|pair| pair[0].at >= pair[1].at));
    // A row is a line, not a copy of what was said.
    assert!(found.hits.iter().all(|hit| hit.sentence.chars().count() < 200));
}

#[test]
fn the_same_history_with_room_is_read_whole_and_costs_what_it_holds() {
    let mut world = World::new("bound-room");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (threads, ids) = crowd(&mut world, &mira, &app, 160, 300);
    let found = world.library_find("zebra", Some(&threads));
    assert_eq!(found.stopped, None);
    assert_eq!(found.hits.len(), ids.len());
    assert_eq!(found.more, 0);
    // The title, the first message and the messages after it: nothing is read twice.
    assert_eq!(found.looked, ids.len() * (1 + 1 + 300));
}

#[test]
fn a_word_that_no_thread_has_is_settled_without_reading_a_message() {
    let mut world = World::new("bound-none");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (threads, ids) = crowd(&mut world, &mira, &app, 40, 300);
    let found = world.library_find("giraffe", Some(&threads));
    assert!(found.hits.is_empty());
    // Only the titles of the tasks were read.
    assert_eq!(found.looked, ids.len());
}

#[test]
fn a_look_that_is_not_wanted_any_more_reads_nothing_and_gives_nothing() {
    let mut world = World::new("bound-stale");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (threads, _) = crowd(&mut world, &mira, &app, 20, 50);
    let found = world.library().find("zebra", Some(&threads), &AtomicBool::new(true));
    assert_eq!(found.stopped, Some(Stopped::Asked));
    assert!(found.hits.is_empty() && found.looked == 0 && found.more == 0);
    assert_eq!(found.said, Said::Nothing);
}

#[test]
fn sources_that_are_not_here_are_passed_by_and_said_and_never_asked_for() {
    let mut world = World::new("bound-offline");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (far, project) = world.far("Remy", "laptop", "/srv/app");
    // A Thread on another Computer: its record is looked at, its Thread is not, and the Computer is not asked about anything.
    let remote = world.add(Spec::new(&far, &app).far("laptop", &project, "/srv/app").title("Zebra census").child("remote-1"));
    // An agent that keeps no file of its Threads.
    let kept_by_agent = world.add(Spec::new(&mira, &app).title("Zebra census").agent("cursor").child("cursor-1"));
    // A Thread that the index does not have yet.
    let new = world.add(Spec::new(&mira, &app).title("Zebra census").child("new-1"));
    let threads = index(vec![thread(Product::Claude, "other", &[(Who::You, "Something else.")])]);
    let found = world.library_find("zebra", Some(&threads));
    assert_eq!(found.hits.len(), 3);
    assert_eq!(found.skipped.elsewhere, vec!["laptop".to_string()]);
    assert_eq!(found.skipped.not_kept, 1);
    assert_eq!(found.skipped.not_read, 1);
    assert_eq!(hit_of(&found, &remote).source, Source::Nowhere);
    assert!(matches!(hit_of(&found, &kept_by_agent).source, Source::Thread { product: Product::Cursor, .. }));
    assert!(matches!(hit_of(&found, &new).source, Source::Thread { product: Product::Claude, .. }));
    assert_eq!(world.ground.asked_far(), 0);
}

#[test]
fn what_the_index_kept_of_a_thread_that_is_gone_is_not_shown() {
    let mut world = World::new("bound-gone");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Count the animals").child("thr-1"));
    // The file of the Thread was taken away after the index had read it.
    let file = world.top.join("thr-1.jsonl");
    std::fs::write(&file, b"{}").unwrap();
    let mut record = thread(Product::Claude, "thr-1", &[(Who::You, "Count the animals."), (Who::Agent, "I counted one zebra.")]);
    let meta = file.metadata().unwrap();
    let row = std::sync::Arc::get_mut(&mut record).unwrap();
    row.len = meta.len();
    row.stamp = crate::session_index::stamp_of(&meta);
    row.file = file.clone();
    let threads = index(vec![record]);
    assert_eq!(tasks_of(&world.library_find("zebra", Some(&threads))), vec![task.to_string()]);
    std::fs::remove_file(&file).unwrap();
    assert!(world.library_find("zebra", Some(&threads)).hits.is_empty());
    // What the record of the task says is still there to be found.
    assert_eq!(tasks_of(&world.library_find("animals", Some(&threads))), vec![task.to_string()]);
}

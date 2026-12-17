//! One task is one row, however many places say the words; two tasks are two rows, whatever they say.

use super::fixtures::*;
use crate::task_find::hit::{Part, Source};
use crate::session_index::Who;
use crate::sessions::Product;

#[test]
fn the_answer_that_the_report_has_and_the_thread_said_is_one_row_and_an_answer() {
    let mut world = World::new("dedupe-answer");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let said = "All lints are fixed; the parser handles every error.";
    let task = world.add(Spec::new(&mira, &app).title("Count the lints").child("thr-1").report(said));
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Count the lints."), (Who::Agent, said)])]);
    let found = world.library_find("handles", Some(&threads));
    assert_eq!(found.hits.len(), 1);
    let hit = hit_of(&found, &task);
    assert_eq!(hit.part, Part::Answer);
    assert_eq!(hit.who, None);
    // It can be gone to, so it is gone to as the message that it is.
    assert!(matches!(hit.source, Source::Message(_)));
}

#[test]
fn a_message_that_is_delivered_twice_to_the_thread_is_one_row() {
    let mut world = World::new("dedupe-twice");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Count the lints").child("thr-1"));
    let threads = index(vec![thread(
        Product::Claude,
        "thr-1",
        &[(Who::You, "Count the lints."), (Who::Agent, "The registry is down."), (Who::Agent, "The registry is down."), (Who::Agent, "The registry is down.")],
    )]);
    let found = world.library_find("registry", Some(&threads));
    assert_eq!(tasks_of(&found), vec![task.to_string()]);
    let Source::Message(message) = &found.hits[0].source else { panic!("{:?}", found.hits[0].source) };
    // The first of them is the one that is gone to.
    assert_eq!(message.nth, 0);
}

#[test]
fn two_assignments_that_say_the_same_words_are_two_rows() {
    let mut world = World::new("dedupe-same-words");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let brief = "Audit the retry logic and the backoff.";
    let first = world.add(Spec::new(&mira, &app).title("Audit retries").brief(brief).child("thr-1").made(1_000));
    let second = world.add(Spec::new(&mira, &app).title("Audit retries").brief(brief).child("thr-2").made(1_100));
    let threads = index(vec![
        thread(Product::Claude, "thr-1", &[(Who::You, brief), (Who::Agent, "Reading.")]),
        thread(Product::Claude, "thr-2", &[(Who::You, brief), (Who::Agent, "Reading.")]),
    ]);
    let found = world.library_find("retry backoff", Some(&threads));
    assert_eq!(tasks_of(&found), vec![second.to_string(), first.to_string()]);
    let ids: Vec<&str> = found
        .hits
        .iter()
        .map(|hit| match &hit.source {
            Source::Message(message) => message.id.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(ids, vec!["thr-2", "thr-1"]);
    assert!(found.hits.iter().all(|hit| hit.part == Part::Assignment));
}

#[test]
fn the_title_the_brief_and_the_first_message_of_one_task_are_one_row() {
    let mut world = World::new("dedupe-assignment");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Audit the retry logic").brief("Audit the retry logic and the backoff.").child("thr-1"));
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Audit the retry logic and the backoff."), (Who::Agent, "Reading.")])]);
    let found = world.library_find("retry", Some(&threads));
    assert_eq!(found.hits.len(), 1);
    assert_eq!(hit_of(&found, &task).part, Part::Assignment);
}

#[test]
fn a_report_and_a_thread_that_say_different_things_stay_what_the_best_of_them_is() {
    let mut world = World::new("dedupe-different");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Mirror the packages").child("thr-1").report("Blocked: needs credentials for the registry."));
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Mirror the packages."), (Who::Agent, "I tried the registry twice.")])]);
    let found = world.library_find("registry", Some(&threads));
    assert_eq!(found.hits.len(), 1);
    let hit = hit_of(&found, &task);
    assert_eq!(hit.part, Part::Reply);
    assert_eq!(hit.who, Some(Who::Agent));
    // Where the Thread does not say it the record does, and it is an answer.
    let by_record = world.library_find("credentials", Some(&threads));
    assert_eq!(hit_of(&by_record, &task).part, Part::Answer);
}

#[test]
fn the_same_look_twice_is_the_same_rows() {
    let mut world = World::new("dedupe-stable");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    for _ in 0..4 {
        world.add(Spec::new(&mira, &app).title("Check the parser").made(1_000));
    }
    assert_eq!(world.find("parser"), world.find("parser"));
    assert_eq!(world.find("parser").hits.len(), 4);
}

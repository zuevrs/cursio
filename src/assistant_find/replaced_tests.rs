//! A preview that was taken back and made again is one task in the tasks of assistants, as it is on the assistant's page (`assistant_tasks::replaced`): the one that stands in its place is the row, in a look
//! for words and in a list, and a row goes where it went before. A task that was taken back with nothing made in its place, or that stopped some other way, is a row like any other. The earlier preview is
//! judged among the tasks that may be looked at now, so a task that another assistant, Project or account made, or one that this look does not show, never takes another out of it and is not told by it.

use super::engine::Limits;
use super::fixtures::*;
use super::library::Library;
use crate::assistant_hand::status_of;
use crate::assistant_tasks::id::OperationId;
use crate::assistants::id::AssistantId;
use crate::session_index::Who;
use crate::sessions::Product;
use crate::task_find::hit::{Found, Gone, Part, Source};
use crate::task_find::port::Tasks as _;
use serde_json::json;
use std::sync::atomic::AtomicBool;

/// The file says that `old` was taken back before it started and, where `fresh` is given, that it was made again as `fresh`: what a preview that a person changed leaves behind.
fn taken_back(world: &mut World, old: &OperationId, fresh: Option<&OperationId>) {
    world.edit(|rows| {
        let row = rows.iter_mut().find(|row| row["id"] == json!(old.as_str())).expect("the task is in the file");
        row["phase"] = json!("ended");
        row["outcome"] = json!("withdrawn");
        if let Some(fresh) = fresh {
            row["replaced_by"] = json!(fresh.as_str());
        }
    });
}

/// A preview that a person changed before saying yes to it: the first was taken back, and the second stands in its place and went on to be done by a Thread of its own.
fn made_again(world: &mut World, owner: &AssistantId, folder: &Folder) -> (OperationId, OperationId) {
    let first = world.add(Spec::new(owner, folder).title("Check ordering").made(1_000));
    let second = world.add(Spec::new(owner, folder).title("Check ordering").child("thr-1").report("Ordering is stable.").made(1_100));
    taken_back(world, &first, Some(&second));
    (first, second)
}

/// The tasks of the rows, whatever their order: the order that the tasks were made in, as their ids are.
fn rows_of(found: &Found) -> Vec<String> {
    let mut ids = tasks_of(found);
    ids.sort();
    ids
}

#[test]
fn a_preview_that_was_made_again_is_one_row_in_a_look_and_in_a_list_and_it_is_the_one_that_stands() {
    let mut world = World::new("replaced-one-row");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (first, second) = made_again(&mut world, &mira, &app);

    // Both say the words (the title is the same), and only the one that stands in the place of the other is a row.
    assert_eq!(tasks_of(&world.find("ordering")), vec![second.to_string()]);
    assert_eq!(tasks_of(&world.find("@Mira")), vec![second.to_string()], "a list that the filters make is of tasks too");
    assert_eq!(world.find("ordering").more, 0);

    // Nothing is taken out of the file, and what the file says of each task, by its id, is what it says: the earlier one was taken back, and what replaced it.
    assert_eq!(world.tasks().read().all().len(), 2);
    let said = status_of(&world.tasks(), first.as_str()).unwrap();
    assert_eq!((said.state, said.replaced_by), ("withdrawn", Some(second.to_string())));
    assert_eq!(status_of(&world.tasks(), second.as_str()).unwrap().state, "complete");
}

#[test]
fn a_preview_that_was_made_again_more_than_once_leaves_only_the_last_row_and_that_one_is_a_row_whatever_became_of_it() {
    let mut world = World::new("replaced-chain");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let a = world.add(Spec::new(&mira, &app).title("Check ordering").made(1_000));
    let b = world.add(Spec::new(&mira, &app).title("Check ordering").made(1_100));
    let c = world.add(Spec::new(&mira, &app).title("Check ordering").made(1_200));
    taken_back(&mut world, &a, Some(&b));
    taken_back(&mut world, &b, Some(&c));
    assert_eq!(tasks_of(&world.find("ordering")), vec![c.to_string()]);
    // A person says no to the one that stands: it is a task that was taken back, it is the last of them, and it says so.
    taken_back(&mut world, &c, None);
    assert_eq!(tasks_of(&world.find("ordering")), vec![c.to_string()]);
    assert_eq!(status_of(&world.tasks(), c.as_str()).unwrap().state, "withdrawn");
}

#[test]
fn a_task_that_was_taken_back_with_nothing_in_its_place_or_that_stopped_some_other_way_stays_a_row() {
    let mut world = World::new("replaced-truly-stopped");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let said_no = world.add(Spec::new(&mira, &app).title("Check ordering of the sort").made(1_000));
    let stopped = world.add(Spec::new(&mira, &app).title("Check ordering of the merge").made(1_010));
    let lost = world.add(Spec::new(&mira, &app).title("Check ordering of the scan").made(1_020));
    let stands = world.add(Spec::new(&mira, &app).title("Check ordering of the join").made(1_030));
    // A person said no to the first and made nothing in its place.
    taken_back(&mut world, &said_no, None);
    // The second stopped some other way: a link to a later task is only ever written for a preview that was taken back, and it is not believed for any other.
    world.edit(|rows| {
        rows[1]["phase"] = json!("ended");
        rows[1]["outcome"] = json!("stopped");
        rows[1]["replaced_by"] = json!(stands.as_str());
    });
    // The third was taken back for a task that the file does not have any more: nothing stands in its place, and it is not hidden for it.
    let gone = OperationId::parse(&format!("task-{:032x}", 99)).unwrap();
    taken_back(&mut world, &lost, Some(&gone));

    let all = vec![said_no.to_string(), stopped.to_string(), lost.to_string(), stands.to_string()];
    assert_eq!(rows_of(&world.find("ordering")), all);
    assert_eq!(rows_of(&world.find("@Mira")), all);
}

#[test]
fn a_row_given_before_the_preview_was_changed_is_judged_by_its_own_task_and_opens_no_other_thread() {
    let mut world = World::new("replaced-stale-row");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let first = world.add(Spec::new(&mira, &app).title("Check ordering").made(1_000));
    let before = world.find("ordering");
    assert_eq!(tasks_of(&before), vec![first.to_string()]);
    let given = before.hits[0].clone();

    // The person changes the preview: the first is taken back, and the one that stands in its place has a Thread of its own.
    let second = world.add(Spec::new(&mira, &app).title("Check ordering").child("thr-1").made(1_100));
    taken_back(&mut world, &first, Some(&second));
    let now = world.find("ordering");
    assert_eq!(tasks_of(&now), vec![second.to_string()]);

    // The row that was given is still judged by the task that it was made for, which has no Thread: the Thread of the one that took its place is not opened in its place.
    assert_eq!(world.library().open(&given), Err(Gone::NoThread));
    // The row of the one that stands goes to its own Thread.
    let Ok(Source::Thread { id, .. }) = world.library().open(hit_of(&now, &second)) else { panic!("its own Thread") };
    assert_eq!(id, "thr-1");
}

#[test]
fn the_row_of_the_one_that_stands_goes_to_the_message_of_its_own_thread() {
    let mut world = World::new("replaced-goes");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (first, second) = made_again(&mut world, &mira, &app);
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Check ordering."), (Who::Agent, "Ordering is stable.")])]);

    let found = world.library_find("ordering", Some(&threads));
    assert_eq!(tasks_of(&found), vec![second.to_string()], "the earlier preview, which has nothing to go to, is not a row");
    assert!(!tasks_of(&found).contains(&first.to_string()));
    let row = hit_of(&found, &second).clone();
    let Source::Message(message) = &row.source else { panic!("a message of the Thread: {:?}", row.source) };
    assert_eq!(message.id, "thr-1");
    // What a row goes to is judged again, and is the same.
    assert_eq!(world.library().open(&row), Ok(row.source.clone()));
    // The answer that the task gave is found as the answer, in the same one row.
    let answer = world.library_find("stable", Some(&threads));
    assert_eq!(tasks_of(&answer), vec![second.to_string()]);
    assert_eq!(hit_of(&answer, &second).part, Part::Answer);
}

#[test]
fn the_count_of_tasks_that_a_look_does_not_give_is_a_count_of_tasks_and_not_of_earlier_previews() {
    let mut world = World::new("replaced-count");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (_first, second) = made_again(&mut world, &mira, &app);
    world.add(Spec::new(&mira, &app).title("Check ordering of the join").made(900));
    let library = Library::at(world.people(), world.tasks(), world.ground.clone()).limited(Limits { rows: 1, looked: 10_000 });
    let found = library.find("ordering", None, &AtomicBool::new(false));
    assert_eq!(tasks_of(&found), vec![second.to_string()]);
    assert_eq!(found.more, 1, "one task more, and not two: the earlier preview is no task of its own");
}

#[test]
fn what_another_assistant_a_project_or_an_account_made_replaces_nothing_and_changes_no_row() {
    let mut world = World::new("replaced-no-leak");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let mira = world.personal("Mira", &[&app, &lib]);
    let ann = world.of_project("Ann", &app);
    let by_assistant = world.add(Spec::new(&mira, &app).title("Check ordering by assistant").made(1_000));
    let by_project = world.add(Spec::new(&mira, &app).title("Check ordering by project").made(1_001));
    let by_account = world.add(Spec::new(&mira, &app).title("Check ordering by account").made(1_002));
    let of_ann = world.add(Spec::new(&ann, &app).title("Check ordering by assistant").made(1_100));
    let in_lib = world.add(Spec::new(&mira, &lib).title("Check ordering by project").made(1_101));
    let on_private = world.add(Spec::new(&mira, &app).title("Check ordering by account").account("private").made(1_102));
    // Each preview was taken back and says that a task of another assistant, of another Project and of another account stands in its place: nothing that the file would have written.
    taken_back(&mut world, &by_assistant, Some(&of_ann));
    taken_back(&mut world, &by_project, Some(&in_lib));
    taken_back(&mut world, &by_account, Some(&on_private));

    // The agent is signed in as `work`: what was made for `private` is not looked at, and it hides nothing. The others are looked at, and are rows of their own.
    let each = vec![by_assistant.to_string(), by_project.to_string(), by_account.to_string(), of_ann.to_string(), in_lib.to_string()];
    assert_eq!(rows_of(&world.find("ordering")), each);
    assert_eq!(rows_of(&world.find("@Mira ordering")), vec![by_assistant.to_string(), by_project.to_string(), by_account.to_string(), in_lib.to_string()]);

    // The assistant that made one of them is put away and the Project of another is taken back: what each took out of the look takes nothing else out of it.
    let seen = world.assistant(&ann).revision;
    world.people().archive(&ann, seen).unwrap();
    let seen = world.assistant(&mira).revision;
    world.people().revoke_project(&mira, seen, &lib.project).unwrap();
    assert_eq!(rows_of(&world.find("ordering")), vec![by_assistant.to_string(), by_project.to_string(), by_account.to_string()]);
}

#[test]
fn a_replacement_that_lies_with_another_account_takes_nothing_out_of_a_look_and_a_look_says_nothing_of_it() {
    let mut world = World::new("replaced-other-thread");
    world.ground.keep_threads_under(&world.top.join("accounts"));
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let (first, _second) = made_again(&mut world, &mira, &app);
    // The Thread of the task that stands lies where another account keeps its Threads: it is that account's, and a look leaves it out whatever its record says of the account.
    let private = world.top.join("accounts").join("claude").join("private");
    let threads = index(vec![thread_in(&private, Product::Claude, "thr-1", &[(Who::You, "Check ordering."), (Who::Agent, "Ordering is stable.")])]);

    let with = world.library_find("ordering", Some(&threads));
    assert_eq!(tasks_of(&with), vec![first.to_string()], "the earlier preview is the one task that this look may show, and it says what it is");
    assert_eq!(tasks_of(&world.library_find("@Mira", Some(&threads))), vec![first.to_string()]);

    // What the look gives is what it gives where the task that it left out is not in the file at all.
    world.edit(|rows| rows.truncate(1));
    let without = world.library_find("ordering", Some(&threads));
    assert_eq!((with.hits, with.more, with.skipped, with.said, with.stopped), (without.hits, without.more, without.skipped, without.said, without.stopped));
}

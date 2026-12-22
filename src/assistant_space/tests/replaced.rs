//! A preview that a person changed before it began is ONE task on the page: the one that stands is the line, and the one that was taken back for it is left out of the list, its count, Today and
//! the history. What was taken back with nothing made in its place, and what names a replacement that the records do not have, stay as what they are.

use super::*;

/// Ada's preview that was taken back (task 1) and the one that stands in its place (task 2): the same name, the same Project, and the first says what replaced it.
fn edited(world: &World, stands: (Phase, Option<Outcome>)) -> Vec<Operation> {
    let mut first = task(1, &world.ada, &world.app, "Check ordering", Phase::Ended, Some(Outcome::Withdrawn), NOW - 900, NOW - 800);
    first.replaced_by = Some(task_id(2));
    let second = task(2, &world.ada, &world.app, "Check ordering", stands.0, stands.1, NOW - 800, NOW - 100);
    vec![first, second]
}

fn page(world: &World, tasks: &[Operation]) -> Space {
    build(&facts(world, &Zone::utc(), tasks, &[]))
}

fn keys(items: &[Item]) -> Vec<String> {
    items.iter().map(|item| item.key.clone()).collect()
}

#[test]
fn a_preview_that_was_made_again_is_one_task_and_the_one_that_stands_is_its_line() {
    let world = world();
    let (first, second) = (task_id(1), task_id(2));
    let tasks = edited(&world, (Phase::Ended, Some(Outcome::Done)));
    let space = page(&world, &tasks);
    assert_eq!(keys(&space.tasks), [second.to_string()], "one line, and it is the one that stands");
    assert_eq!(space.tasks[0].stand, Stand::Done, "not a stopped one beside it");
    assert_eq!(space.task_count(), 1, "the count of the tab counts the work once");
    assert_eq!(keys(&space.today.items), [second.to_string()], "and so does Today");
    assert!(space.events.iter().all(|event| !event.key.contains(first.as_str())), "the history has no line for the preview that was taken back");
    assert!(space.events.iter().any(|event| event.key == format!("stood-{second}")), "and the one that stands tells how it ended");
    assert_eq!(tasks[0].replaced_by, Some(second), "the record of the first still says what replaced it");
    assert_eq!((tasks[0].phase, tasks[0].outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "and that it was taken back");
}

#[test]
fn the_one_line_follows_what_stands_in_whatever_state_it_is() {
    let world = world();
    let second = task_id(2).to_string();
    for (phase, outcome, stand) in [
        (Phase::Proposed, None, Stand::NeedsYou(Need::Yes)),
        (Phase::Running, None, Stand::Working),
        (Phase::NeedsAnswer, None, Stand::NeedsYou(Need::Answer)),
        (Phase::Ended, Some(Outcome::Done), Stand::Done),
        (Phase::Ended, Some(Outcome::Failed), Stand::Failed),
        (Phase::Ended, Some(Outcome::Blocked), Stand::Blocked),
        (Phase::Ended, Some(Outcome::Stopped), Stand::Stopped),
    ] {
        let space = page(&world, &edited(&world, (phase, outcome)));
        assert_eq!(keys(&space.tasks), [second.clone()], "{phase:?} {outcome:?}");
        assert_eq!(space.tasks[0].stand, stand, "{phase:?} {outcome:?}");
        assert_eq!(space.task_count(), 1, "{phase:?} {outcome:?}");
        assert_eq!(keys(&space.today.items), [second.clone()], "{phase:?} {outcome:?}");
    }
}

#[test]
fn a_task_that_was_taken_back_with_nothing_made_in_its_place_is_still_a_stopped_task() {
    let world = world();
    let alone = task(1, &world.ada, &world.app, "Check ordering", Phase::Ended, Some(Outcome::Withdrawn), NOW - 900, NOW - 800);
    let space = page(&world, std::slice::from_ref(&alone));
    assert_eq!(keys(&space.tasks), [alone.id.to_string()]);
    assert_eq!(space.tasks[0].stand, Stand::Stopped, "a person said no, and the page says so");
    assert_eq!(space.task_count(), 1);
    assert!(space.events.iter().any(|event| event.key == format!("stood-{}", alone.id) && event.how == Stand::Stopped.words()));
}

#[test]
fn what_stopped_some_other_way_stays_whatever_the_record_says_it_was_replaced_by() {
    let world = world();
    for how in [Outcome::Stopped, Outcome::Failed, Outcome::Blocked, Outcome::Dropped] {
        let mut tasks = edited(&world, (Phase::Ended, Some(Outcome::Done)));
        tasks[0].outcome = Some(how);
        let space = page(&world, &tasks);
        assert_eq!(space.task_count(), 2, "{how:?} is not a preview that was taken back: it is a task, and the one that stands is another");
        assert!(keys(&space.tasks).contains(&tasks[0].id.to_string()), "{how:?}");
    }
}

#[test]
fn a_replacement_that_the_records_do_not_have_hides_nothing() {
    let world = world();
    let tasks = edited(&world, (Phase::Ended, Some(Outcome::Done)));
    // The one that stands is not in the file any more: the first is shown, as stopped, and nothing is made up in its place.
    let space = page(&world, &tasks[..1]);
    assert_eq!(keys(&space.tasks), [task_id(1).to_string()]);
    assert_eq!(space.tasks[0].stand, Stand::Stopped);
    assert_eq!(space.task_count(), 1);
    // What it names belongs to another assistant, or to another Project: that is no replacement of this one.
    let mut other = tasks.clone();
    other[1].owner = world.other.clone();
    assert_eq!(keys(&page(&world, &other).tasks), [task_id(1).to_string()], "another assistant's task does not stand in its place");
    let mut elsewhere = tasks;
    elsewhere[1].project = world.elsewhere.clone();
    assert_eq!(keys(&page(&world, &elsewhere).tasks), [task_id(1).to_string()], "nor does a task of another Project");
}

#[test]
fn a_preview_changed_twice_is_one_line_and_a_last_one_that_was_said_no_to_stays_as_stopped() {
    let world = world();
    let mut first = task(1, &world.ada, &world.app, "Check ordering", Phase::Ended, Some(Outcome::Withdrawn), NOW - 900, NOW - 800);
    first.replaced_by = Some(task_id(2));
    let mut second = task(2, &world.ada, &world.app, "Check ordering", Phase::Ended, Some(Outcome::Withdrawn), NOW - 800, NOW - 600);
    second.replaced_by = Some(task_id(3));
    let third = task(3, &world.ada, &world.app, "Check ordering", Phase::Ended, Some(Outcome::Withdrawn), NOW - 600, NOW - 300);
    let space = page(&world, &[first, second, third]);
    assert_eq!(keys(&space.tasks), [task_id(3).to_string()], "the last preview is the one line, though a person said no to it");
    assert_eq!(space.tasks[0].stand, Stand::Stopped);
    assert_eq!(space.task_count(), 1);
}

#[test]
fn the_tasks_of_other_work_beside_a_replaced_preview_are_all_there() {
    let world = world();
    let mut tasks = edited(&world, (Phase::Running, None));
    tasks.push(task(3, &world.ada, &world.app, "Review the installer", Phase::NeedsAnswer, None, NOW - 700, NOW - 700));
    tasks.push(task(4, &world.ada, &world.app, "Build the preview", Phase::Ended, Some(Outcome::Done), NOW - 500, NOW - 400));
    let space = page(&world, &tasks);
    assert_eq!(keys(&space.tasks), [task_id(3).to_string(), task_id(2).to_string(), task_id(4).to_string()], "what asks the person, then what works, then what is done");
    assert_eq!(space.task_count(), 3, "three pieces of work, as many as there are lines");
}

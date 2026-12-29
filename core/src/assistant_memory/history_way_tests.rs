//! The way back from a row of the history to the Thread of a task: whether the binding that gave the task still lists it is not what decides it, and a place that is not the assistant's is opened by nobody.

use super::fixtures::{empty, on, people, source};
use super::record::Source;
use super::source::{Way, way, way_of};
use crate::assistants::agent::Part;
use crate::assistants::binding::MOST_TASKS;

/// The Thread `child` of the task `task`, as a row of the history says it (`assistant_triggers::history::thread_of`: no message of it is named).
fn of_task(task: &str, child: &str) -> Source {
    Source { task: Some(task.into()), message: None, ..source(child) }
}

fn open(child: &str) -> Way {
    Way::Open { agent: "claude".into(), session: child.into(), message: None }
}

#[test]
fn a_task_that_its_binding_has_let_go_of_still_has_its_way_back_in_the_history_of_its_assistant() {
    let mut world = people();
    let binding = world.conversation_of_mira("conv-a", "work");
    let given = MOST_TASKS + 3;
    for n in 0..given {
        world.all.attach_task(&world.mira, &binding, &format!("task-{n}"), None, 6 + n as u64).unwrap();
    }
    let listed = world.all.binding_of(&world.mira, Part::Talks, &world.app).unwrap().tasks.clone();
    assert_eq!(listed.len(), MOST_TASKS, "the binding lists the newest tasks and no more");
    assert!(listed.iter().all(|one| one.id != "task-0") && listed.iter().any(|one| one.id == format!("task-{}", given - 1)));

    // The task that is listed and the task that is not are both opened from the history, each to its own Thread and to no other.
    for n in [0, given - 1] {
        let (task, child) = (format!("task-{n}"), format!("child-{n}"));
        assert_eq!(way_of(&world.all, &world.mira, Some(&of_task(&task, &child)), ""), open(&child), "{task}");
    }

    // A decision keeps the strict rule: its place is a task that a binding lists, and the one that is let go of is nobody's.
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let id = book.save(&at, "Keep the ZIP", Some(Source { task: Some("task-0".into()), ..source("child-0") }), 1).unwrap();
    assert_eq!(way(&world.all, book.get(&id).unwrap(), ""), Way::NotYours);
}

#[test]
fn a_task_that_another_assistant_has_or_that_no_assistant_has_is_not_opened_from_this_ones_history() {
    let mut world = people();
    let binding = world.conversation_of_mira("conv-a", "work");
    world.all.attach_task(&world.mira, &binding, "task-1", None, 6).unwrap();
    let pavels = world.all.bind(&world.pavel, Part::Talks, &world.other_app, &on("work"), 5).unwrap();
    world.all.attach_task(&world.pavel, &pavels, "task-p", None, 6).unwrap();

    assert_eq!(way_of(&world.all, &world.mira, Some(&of_task("task-1", "child-1")), ""), open("child-1"), "its own task, listed");
    assert_eq!(way_of(&world.all, &world.mira, Some(&of_task("task-p", "child-p")), ""), Way::NotYours, "a task that Pavel's binding lists is Pavel's");
    assert_eq!(way_of(&world.all, &world.pavel, Some(&of_task("task-1", "child-1")), ""), Way::NotYours, "and Mira's is not Pavel's");

    let elsewhere = Source { host: "build-box".into(), ..of_task("task-0", "child-0") };
    assert_eq!(way_of(&world.all, &world.mira, Some(&elsewhere), ""), Way::Elsewhere { host: "build-box".into() }, "a task of another Computer is not opened here, listed or not");

    // An assistant that is let go of has no history: whatever a row says, nothing is opened for it.
    let seen = world.all.get(&world.mira).unwrap().revision;
    world.all.archive(&world.mira, seen, 8).unwrap();
    assert_eq!(way_of(&world.all, &world.mira, Some(&of_task("task-0", "child-0")), ""), open("child-0"), "one that is put away still has its history");
    let seen = world.all.get(&world.mira).unwrap().revision;
    world.all.let_go(&world.mira, seen).unwrap();
    assert_eq!(way_of(&world.all, &world.mira, Some(&of_task("task-0", "child-0")), ""), Way::NotYours);
}

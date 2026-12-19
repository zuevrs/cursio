//! The question that the Thread of a task waits for (`workspace/delegate.rs`, `delegate_look_after`): when the one that waited is taken and another one waits by the next look, the new one is the task's and
//! the old one is not waited for any more, so that the person is shown the question that the Thread holds and an answer goes to that one. A real window of GPUI's test platform; the agents are
//! stand-ins that write down what they were asked (`Wires`), so that no agent is started and nothing is sent anywhere.

use super::*;

/// A question of the Thread, numbered `id` by the agent.
fn question(id: u64, title: &str) -> Event {
    Event::Ask {
        id,
        what: crate::chat::AskKind::Question,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["The first".into(), "The second".into()],
        shape: crate::chat::Shape::default(),
    }
}

/// What the person says in the Thread to answer the question numbered `id`.
fn answer(id: u64) -> Event {
    Event::Answered { id, label: Some("The first".into()), ok: true }
}

/// Time goes by for the looks that the window makes at the Threads of its tasks, and for what comes of them.
fn looks(cx: &mut TestAppContext, world: &World) {
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

/// The questions of a task as its record holds them, in the order that they were asked: the request that each had, and whether the Thread still waits for it.
fn asks_of(world: &World, op: &str) -> Vec<(String, bool)> {
    task_of(world, op).asks.iter().map(|one| (one.request.clone(), one.is_live())).collect()
}

#[gpui_kit::test]
fn a_question_that_takes_the_place_of_the_one_before_it_between_two_looks_is_the_tasks_question_and_the_old_one_is_not_waited_for(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-next-question");
    let op = begin_by_press(cx, &world, "Check the parser");

    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started, question(1, "Which parser?")]);
    looks(cx, &world);
    assert_eq!((task_of(&world, &op).phase, asks_of(&world, &op)), (Phase::NeedsAnswer, vec![("1".to_string(), true)]), "the first question is the task's");

    // It is answered in the Thread and the next one comes with the answer, so that no look sees the Thread with none that waits.
    hears(cx, &world, CHILD, &[answer(1), question(2, "Which input?")]);
    looks(cx, &world);
    let task = task_of(&world, &op);
    assert_eq!(task.phase, Phase::NeedsAnswer, "the task waits for the next question");
    assert_eq!(asks_of(&world, &op), vec![("1".to_string(), false), ("2".to_string(), true)], "the first is no longer waited for, and the next is");
    assert!(task.asks[1].text.contains("Which input?"), "it is the words of the question that waits now: {:?}", task.asks[1].text);

    // The next one is answered in its turn, and nothing waits: the task goes on.
    hears(cx, &world, CHILD, &[answer(2)]);
    looks(cx, &world);
    assert_eq!((task_of(&world, &op).phase, asks_of(&world, &op)), (Phase::Running, vec![("1".to_string(), false), ("2".to_string(), false)]));
}

#[gpui_kit::test]
fn two_questions_that_were_asked_together_are_each_the_tasks_in_their_turn(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-two-questions");
    let op = begin_by_press(cx, &world, "Check the parser");

    // Both are asked before a look: the Thread shows the last of them, and that is the one that the task waits for first.
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started, question(1, "Which parser?"), question(2, "Which input?")]);
    looks(cx, &world);
    assert_eq!((task_of(&world, &op).phase, asks_of(&world, &op)), (Phase::NeedsAnswer, vec![("2".to_string(), true)]));

    // The last is answered, and the Thread shows the one before it again: the task waits for that, and the one that was answered is not waited for.
    hears(cx, &world, CHILD, &[answer(2)]);
    looks(cx, &world);
    assert_eq!((task_of(&world, &op).phase, asks_of(&world, &op)), (Phase::NeedsAnswer, vec![("2".to_string(), false), ("1".to_string(), true)]), "the question that is left is the task's");

    hears(cx, &world, CHILD, &[answer(1)]);
    looks(cx, &world);
    assert_eq!((task_of(&world, &op).phase, asks_of(&world, &op)), (Phase::Running, vec![("2".to_string(), false), ("1".to_string(), false)]));
}

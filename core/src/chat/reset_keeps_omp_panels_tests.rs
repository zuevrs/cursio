//! The tree of a session and the side questions of omp, when another window asks for the conversation again. The telling again begins with `Reset`, which every window that is open
//! hears, and it is of the same session. A window that has the tree or a topic of side questions open keeps what it was told: both are told to the window that asked for them and to no
//! window that comes later, so nothing would tell them again, and a side question whose answer is still being written would go on arriving into a log that has no topic for it.

use super::*;

fn a_tree() -> Event {
    Event::Tree { turns: vec![TreeTurn { id: "a".into(), text: "first".into(), on_path: true, ..TreeTurn::default() }], append: false, complete: true, error: None }
}

#[test]
fn a_telling_again_leaves_the_tree_that_an_open_window_was_told() {
    let mut log = ChatLog::default();
    log.apply(a_tree());
    let told = log.tree.clone();
    assert!(told.is_some(), "the window was told the tree");
    log.apply(Event::Reset);
    assert_eq!(log.tree, told, "the window that has the tree open still has it after the telling again");
    // What is told after it is counted on from it: an open window takes a tree whose count is above the one it opened on.
    log.apply(a_tree());
    assert_eq!(log.tree.as_ref().map(|tree| tree.seq), Some(2));
}

#[test]
fn a_telling_again_leaves_the_side_questions_and_the_answer_that_is_being_written_goes_on_into_them() {
    let mut log = ChatLog::default();
    log.apply(Event::BtwTurn { topic: "t1".into(), turn: 0, question: "why?".into(), answer: "Because".into(), status: btw::Status::Running, why: None, at: Some(1) });
    log.apply(Event::BtwHistory { order: vec!["t1".into()], why: None, lasting: false });
    assert!(log.btw.topic("t1").is_some(), "the window was told the topic");
    log.apply(Event::Reset);
    assert!(log.btw.topic("t1").is_some(), "the window that has the topic open still has it after the telling again");
    assert!(log.btw.history.is_some(), "and the list of topics that it asked for");
    log.apply(Event::BtwDelta { topic: "t1".into(), text: " of this".into() });
    let answer = log.btw.topic("t1").and_then(|topic| topic.latest()).map(|turn| turn.answer.clone());
    assert_eq!(answer.as_deref(), Some("Because of this"), "the words that are still being written are added to the answer that was there");
}

#[test]
fn a_telling_again_is_counted_so_that_a_panel_that_is_open_asks_omp_for_the_topics_it_may_have_missed() {
    let mut log = ChatLog::default();
    log.apply(Event::BtwTurn { topic: "t1".into(), turn: 0, question: "why?".into(), answer: "Because".into(), status: btw::Status::Running, why: None, at: Some(1) });
    let (again, changes) = (log.btw.again, log.btw.changes);
    log.apply(Event::Reset);
    assert_eq!(log.btw.again, again + 1, "a panel reads this to know that the window was told again, and that omp may have gone on meanwhile");
    assert!(log.btw.changes > changes, "and the log says that it changed, which is what a panel looks at to take it in");
    assert!(log.btw.topic("t1").is_some_and(|topic| topic.running()), "the telling again says nothing of omp's side questions: what the window had stays as it was, at work");
    log.apply(Event::Reset);
    assert_eq!(log.btw.again, again + 2, "each telling again is counted");
}

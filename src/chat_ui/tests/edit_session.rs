//! The field that changes what was said already (b3285, `edit_session.rs`), apart from the window: the moves that put a message back where it stood, which session holds a place in
//! the engine's queue, and which goals can be written again from their line.

use super::*;
use crate::chat::Goal;
use crate::chat_ui::edit_session::{Session, Subject, moves_back};
use strip::GoalWords;

fn message(place: usize, held: Option<usize>) -> Session {
    Session { subject: Subject::Message { place, held, words: "fix the build".into(), files: Vec::new() }, draft: String::new(), draft_files: Vec::new() }
}

fn goal_session() -> Session {
    Session { subject: Subject::Goal { objective: "ship the release".into() }, draft: String::new(), draft_files: Vec::new() }
}

#[test]
fn the_moves_that_put_a_message_back_take_it_from_the_end_of_the_queue_to_the_place_it_had() {
    assert_eq!(moves_back(1, 3), [(3, 2), (2, 1)]);
    assert_eq!(moves_back(0, 2), [(2, 1), (1, 0)]);
    assert!(moves_back(2, 2).is_empty(), "it stood last: it is where it was");
    assert!(moves_back(3, 1).is_empty(), "the queue is shorter than it was: there is nothing to pass");
    // Played out on a queue, for every place that a message can have had: it is taken out, said again (it stands last), moved back, and the order is the order it had.
    for len in 1..8usize {
        for place in 0..len {
            let before: Vec<usize> = (0..len).collect();
            let mut queue: Vec<usize> = before.iter().copied().filter(|item| *item != place).collect();
            queue.push(place);
            for (from, to) in moves_back(place, len - 1) {
                queue.swap(from, to);
            }
            assert_eq!(queue, before, "place {place} of {len}");
        }
    }
}

#[test]
fn only_a_message_that_waited_in_the_engines_queue_has_a_place_in_it_to_go_back_to() {
    assert_eq!(message(2, None).queue_place(), Some(2));
    assert_eq!(message(2, Some(0)).queue_place(), None, "one that waited for the agent to come up has its place in the window's own list");
    assert_eq!(goal_session().queue_place(), None);
    assert!(goal_session().is_goal() && !message(0, None).is_goal());
    // Each says what it changes: the words of the empty field and of the banner are not the same for a message and for the goal.
    assert_ne!(goal_session().placeholder(), message(0, None).placeholder());
    assert_ne!(goal_session().banner(), message(0, None).banner());
    assert_ne!(message(0, None).placeholder(), message(0, None).banner(), "the empty field's words go on where the banner's end");
}

#[test]
fn a_goal_that_the_agent_keeps_as_a_turn_can_be_written_again_and_one_that_it_keeps_as_state_of_its_session_cannot() {
    let omp = Goal { id: "g".into(), objective: "ship the release".into(), status: "active".into(), ..Goal::default() };
    assert!(GoalWords::of(&omp).editable, "omp's goal, at work");
    assert!(GoalWords::of(&Goal { status: "paused".into(), ..omp.clone() }).editable, "and put aside");
    assert!(GoalWords::of(&Goal { status: "completed".into(), ..omp.clone() }).editable, "and done: it can be made again with other words");
    let air = Goal { actions: Some(vec!["set".into(), "clear".into()]), ..omp };
    assert!(!GoalWords::of(&air).editable, "the agent keeps it as the state of its session: nothing here can make it again");
}

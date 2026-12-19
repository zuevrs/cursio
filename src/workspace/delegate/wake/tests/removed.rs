//! What the window's own `Wake` does when the card takes background work away (`Wake::remove`): work that nothing holds goes, as it stands, and what it ran stays in the history; a try that waits for a yes, and a
//! Thread that works for it, hold it, and the refusal leaves it exactly as it was. Where a try waits for a yes the card says where (`waiting_hint`). The assistants, the tasks, the yes's and the triggers
//! are files of the test's own; no agent is started and no account is read.

use super::*;
use crate::workspace::assistant_notes_background::{lines_of, removable, waiting_hint};

/// How the one trigger of Mira is listed at `now`, with what the card makes of it.
fn listed(rig: &Rig, now: i64) -> Wakes {
    let mut shown = rig.engine.shown(&rig.mira, now);
    assert_eq!(shown.len(), 1, "the trigger of the assistant is listed, and no other");
    shown.remove(0)
}

#[test]
fn work_that_was_never_tried_is_taken_away_and_nothing_else_is_touched() {
    let rig = rig("remove-new");
    let id = rig.make();
    assert_eq!(rig.engine.remove(&id), Ok(()), "nothing holds it");
    assert!(rig.engine.shown(&rig.mira, NOW + 1).is_empty(), "it is not listed any more");
    assert!(rig.triggers.read().all().is_empty(), "and not kept");
    assert!(rig.stores.tasks.read().all().is_empty() && rig.stores.grants.read().grants().is_empty(), "no task was written and no yes was asked for");
    assert!(rig.agents.begun().is_empty(), "no agent was started");
    assert_eq!(rig.engine.remove(&id), Err(WakeFault::Unknown(id.clone())), "a second press finds nothing there, and says so");

    // A fresh engine over the same files finds it gone: it was written, not only hidden.
    let later = Engine::at(rig.stores.clone(), rig.triggers.clone(), Rc::new(Look::default()));
    assert!(later.shown(&rig.mira, NOW + 2).is_empty());
}

#[test]
fn a_try_that_waits_for_a_yes_and_a_thread_that_works_for_it_hold_the_work_and_a_refusal_changes_nothing() {
    let rig = rig("remove-held");
    let id = rig.make();
    rig.engine.act(&id, Do::Try, NOW + 1).expect("the try is taken");
    let kept = rig.triggers.read().all().to_vec();

    assert_eq!(rig.engine.remove(&id), Err(WakeFault::Busy), "a try that waits for the person's yes holds it");
    assert_eq!(rig.triggers.read().all(), kept.as_slice(), "and the refusal changed nothing");
    assert_eq!(rig.task().phase, Phase::Proposed, "the preview still waits");
    let waiting = listed(&rig, NOW + 2);
    assert!(!removable(waiting.status.said, waiting.status.last_run.as_ref().map(|line| line.stage)), "so the card does not offer it");

    // The yes begins the Thread, and the work stays held while the Thread goes.
    let task = rig.task();
    let grant = rig.stores.grants.read().grants()[0].clone();
    let config = crate::config::Config::default();
    rig.doors(|handoffs| {
        handoffs.approve(&task.id, &grant.preview, &here(&config)).expect("the yes is taken");
        handoffs.start(&task.id, &here(&config)).expect("the Thread is begun");
    });
    assert_eq!(rig.status(NOW + 3).last_run.as_ref().map(|line| line.stage), Some(Stage::Running), "its Thread works");
    assert_eq!(rig.engine.remove(&id), Err(WakeFault::Busy), "and it holds the work");
    assert_eq!(rig.triggers.read().all().len(), 1, "which is still kept");
    assert_eq!(rig.agents.begun().len(), 1, "no other Thread was begun by any of this");
}

#[test]
fn after_a_no_the_work_goes_and_what_it_asked_stays_in_the_history() {
    let rig = rig("remove-no");
    let id = rig.make();
    rig.engine.act(&id, Do::Try, NOW + 1).expect("the try is taken");
    let task = rig.task();
    rig.doors(|handoffs| handoffs.decline(&task.id)).expect("a no is taken");

    let ended = listed(&rig, NOW + 2);
    assert!(removable(ended.status.said, ended.status.last_run.as_ref().map(|line| line.stage)), "the wait is over, so the card offers it again");
    let rows = rig.engine.rows(&rig.mira).len();
    assert!(rows >= 1, "what the try asked is in the history");

    assert_eq!(rig.engine.remove(&id), Ok(()), "nothing holds it now");
    assert!(rig.engine.shown(&rig.mira, NOW + 3).is_empty(), "it is not listed any more");
    assert_eq!(rig.engine.rows(&rig.mira).len(), rows, "but its history stays");
    assert_eq!(rig.triggers.read().receipts().len(), 1, "with the receipt of the try");
    assert_eq!(rig.stores.tasks.read().all().len(), 1, "and the task that was said no to");
    assert!(rig.agents.begun().is_empty(), "nothing was ever begun");
}

#[test]
fn a_try_that_waits_for_a_yes_says_where_to_answer_and_nothing_says_it_before_or_after() {
    let rig = rig("remove-hint");
    let id = rig.make();
    let before = listed(&rig, NOW + 1);
    assert_eq!(waiting_hint(&before.status), None, "nothing waits yet");

    rig.engine.act(&id, Do::Try, NOW + 2).expect("the try is taken");
    let waiting = listed(&rig, NOW + 3);
    let hint = waiting_hint(&waiting.status).expect("the card says where the try waits");
    assert!(lines_of(&waiting, NOW + 3).iter().any(|(words, _)| *words == hint), "among the lines of the work");
    assert!(!lines_of(&before, NOW + 1).iter().any(|(words, _)| *words == hint), "and only where something waits");

    let task = rig.task();
    rig.doors(|handoffs| handoffs.decline(&task.id)).expect("a no is taken");
    let ended = listed(&rig, NOW + 4);
    assert_eq!(waiting_hint(&ended.status), None, "a no ends the wait, and with it the line");
    assert!(!lines_of(&ended, NOW + 4).iter().any(|(words, _)| *words == hint));
}

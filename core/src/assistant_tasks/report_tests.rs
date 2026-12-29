//! What a task's parent is told when the task is over: the Thread's own last words, bounded, with the link to the rest; told once, kept while the conversation is closed, never told again on a
//! guess, and each under a key of its own so that tasks that end in any order are told in any order.

use super::Fault;
use super::deliver::{Ending, MOST_REPORT};
use super::dispatch::Dispatched;
use super::fakes::{Heard, Reply, Rig, Standing};
use super::fixtures::{Case, case, child, parent};
use super::id::OperationId;
use super::phase::{Outcome, Phase, Reason};
use super::record::{AskKind, AskState, Delivery, Kind};
use super::refusal::Refused;
use super::report::{End, Finished, Sweep, Told};
use super::steer::{Actor, FollowUp, Followed};

fn done(words: &str) -> End<'_> {
    End { how: Ending::Done, words }
}

/// The Thread `native` of a task says it is done, as the run `run` of Cursio hears it.
fn finish(rig: &Rig, run: &str, native: &str, how: Ending, words: &str) -> Finished {
    rig.dispatcher(run).finished(&child(native), &End { how, words }).unwrap()
}

/// A task for the conversation `thread`, started: where a test of tasks that come from two conversations begins.
fn running_for(rig: &Rig, thread: &str, press: &str) -> (OperationId, String) {
    let id = rig.waiting_as(&Case { caller: parent(thread), ..case(&rig.world, press) });
    match rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap() {
        Dispatched::Started { native, .. } => (id, native),
        other => panic!("a task that waits is started now, not {other:?}"),
    }
}

fn keys(heard: &[Heard]) -> Vec<String> {
    heard.iter().map(|one| one.key.clone()).collect()
}

#[test]
fn a_thread_that_is_done_ends_its_task_and_its_own_last_words_are_told_to_the_parent_once() {
    let rig = Rig::new("report-done");
    let (id, native) = rig.running("press-1");
    // Nothing is asked for to tell a result: the grant is gone and the budget is used up, and it is told all the same.
    rig.authority.refuse("the grant was taken back");
    rig.spend.spent("the budget is used up");
    let checks = rig.authority.checks();

    let words = "The error handling is complete except in lex(), where a bad escape is skipped.";
    let got = finish(&rig, "run-a", &native, Ending::Done, words);
    assert!(got.fresh);
    assert_eq!((got.id.clone(), got.told), (id.clone(), Told::Delivered { receipt: "seen-1".to_string() }));

    let task = rig.op(&id);
    assert_eq!((task.phase, task.outcome, task.reason), (Phase::Ended, Some(Outcome::Done), None));
    let report = task.report.clone().unwrap();
    assert_eq!((report.kind, report.text.as_str(), report.cut), (Kind::Result, words, false), "the Thread's own words, as they were");
    assert_eq!(report.link, child(&native), "and the way to the rest of what it did");
    assert_eq!(task.delivery, Delivery::Delivered { at: 1_000, receipt: "seen-1".to_string() });
    assert!(!task.owes_delivery() && task.is_settled());

    let heard = rig.parent.heard();
    assert_eq!(heard.len(), 1);
    assert_eq!((heard[0].to.as_str(), heard[0].key.as_str(), heard[0].kind, heard[0].text.as_str(), heard[0].cut), ("parent-1", id.report_key(0).as_str(), Kind::Result, words, false));
    assert_eq!((heard[0].link.clone(), heard[0].task.clone(), heard[0].title.as_str()), (child(&native), id.clone(), "Check the parser"), "it says which task it is about");

    assert_eq!(rig.authority.checks(), checks, "no grant was asked");
    assert_eq!((rig.agents.sessions(), rig.agents.seen().len(), rig.agents.messages().len(), rig.agents.answers().len(), rig.agents.stops().len()), (1, 1, 0, 0, 0), "no Thread was started, written to or stopped to say it");
}

#[test]
fn the_same_end_again_is_the_same_end_and_tells_nothing_twice() {
    let rig = Rig::new("report-twice");
    let (id, native) = rig.running("press-1");
    let first = finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    for run in ["run-a", "run-b"] {
        let again = finish(&rig, run, &native, Ending::Done, "all of it is checked, said another way");
        assert!(!again.fresh);
        assert_eq!(again.told, Told::Already { receipt: "seen-1".to_string() });
    }
    assert!(first.fresh);
    assert_eq!(rig.parent.heard().len(), 1);
    assert_eq!(rig.op(&id).report.unwrap().text, "all of it is checked", "the first words stand");
    assert_eq!(rig.dispatcher("run-b").deliver(&id).unwrap(), Told::Already { receipt: "seen-1".to_string() });
    assert_eq!(rig.parent.heard().len(), 1);
}

#[test]
fn words_are_bounded_and_a_thread_that_said_nothing_is_told_in_plain_words() {
    let rig = Rig::new("report-bounded");
    let (long, native) = rig.running("press-1");
    let said = "word ".repeat(1_000);
    finish(&rig, "run-a", &native, Ending::Done, &said);
    let report = rig.op(&long).report.unwrap();
    assert!(report.cut && report.text.len() <= MOST_REPORT && report.text.ends_with(" […]") && report.text.starts_with("word word"), "{}", report.text);
    let heard = rig.parent.heard();
    assert_eq!((heard[0].text.as_str(), heard[0].cut), (report.text.as_str(), true), "the parent is told what is kept, and that it is cut");

    let (silent, other) = rig.running("press-2");
    finish(&rig, "run-a", &other, Ending::Done, "  \n ");
    let report = rig.op(&silent).report.unwrap();
    // A clean exit without an answer leaves a blocker for the owner.
    assert_eq!((report.kind, report.cut), (Kind::Blocker, false));
    assert_eq!(rig.op(&silent).outcome, Some(Outcome::Blocked));

    // Line breaks stay, as the Thread wrote them; other control characters do not reach the parent.
    let (plain, third) = rig.running("press-3");
    finish(&rig, "run-a", &third, Ending::Done, "first line\n\nsecond\u{7}line  ");
    assert_eq!(rig.op(&plain).report.unwrap().text, "first line\n\nsecond line");
}

#[test]
fn a_thread_that_could_not_go_on_or_failed_tells_its_blocker_and_not_a_result() {
    let rig = Rig::new("report-blocker");
    let (blocked, native) = rig.running("press-1");
    let got = finish(&rig, "run-a", &native, Ending::Blocked, "I need the schema file, which is not in the folder.");
    assert!(matches!(got.told, Told::Delivered { .. }));
    let task = rig.op(&blocked);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Blocked)));
    assert_eq!(task.report.unwrap().kind, Kind::Blocker);

    let (failed, other) = rig.running("press-2");
    finish(&rig, "run-a", &other, Ending::Failed, "");
    let task = rig.op(&failed);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Failed)));
    let report = task.report.unwrap();
    assert_eq!((report.kind, report.text.as_str()), (Kind::Blocker, "The task ended with an error; its Thread has what it did."));

    let heard = rig.parent.heard();
    assert_eq!(heard.iter().map(|one| one.kind).collect::<Vec<_>>(), vec![Kind::Blocker, Kind::Blocker]);
    assert_eq!(keys(&heard), vec![blocked.report_key(0), failed.report_key(0)]);
}

#[test]
fn the_local_result_is_committed_before_parent_delivery_and_only_once() {
    let rig = Rig::new("notice-before-delivery");
    let (id, native) = rig.running("press-result");
    let key = id.report_key(0);
    rig.parent.close("parent-1", true);
    let mut local = Vec::new();
    let end = End { how: Ending::Failed, words: "worker stopped unexpectedly" };
    for run in ["initial", "retry"] {
        let result = rig.dispatcher(run).finish_observed(&child(&native), &key, &end, |task, round, outcome| {
            assert_eq!(rig.op(task).delivery, Delivery::Owed);
            assert!(rig.parent.heard().is_empty());
            local.push((task.clone(), round, outcome));
        }).unwrap();
        assert!(matches!(result.told, Told::Waiting { .. }));
    }
    assert_eq!(local, vec![(id.clone(), 0, Outcome::Failed)]);
    rig.parent.close("parent-1", false);
    assert_eq!(rig.dispatcher("reopen").deliver_owed().unwrap().delivered, vec![id]);
    assert_eq!(rig.parent.heard().len(), 1);
}

#[test]
fn a_closed_conversation_leaves_the_result_owed_and_it_is_told_when_the_conversation_opens() {
    let rig = Rig::new("report-closed");
    let (id, native) = rig.running("press-1");
    rig.parent.close("parent-1", true);

    let got = finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    assert!(got.fresh && matches!(got.told, Told::Waiting { .. }), "{got:?}");
    let task = rig.op(&id);
    assert_eq!((task.phase, task.outcome, task.delivery.clone()), (Phase::Ended, Some(Outcome::Done), Delivery::Owed));
    assert_eq!(task.note.as_deref(), Some("the conversation is closed"));
    assert!(task.owes_delivery() && !task.is_settled(), "a result that is owed is not let go of");
    assert!(rig.parent.heard().is_empty());

    // Asking again while it is closed changes nothing and the result is still there.
    let sweep = rig.dispatcher("run-b").deliver_owed().unwrap();
    assert_eq!(sweep, Sweep { waiting: vec![id.clone()], ..Sweep::default() });
    assert_eq!(rig.op(&id).delivery, Delivery::Owed);

    // The task cannot be taken up again over a result that nobody was told.
    let refused = rig.dispatcher("run-b").follow_up(&FollowUp { id: &id, by: Actor::Person, press: "f-1", text: "now the printer" }, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Owed(_))), "{refused}");

    rig.parent.close("parent-1", false);
    let sweep = rig.dispatcher("run-b").deliver_owed().unwrap();
    assert_eq!(sweep, Sweep { delivered: vec![id.clone()], ..Sweep::default() });
    let task = rig.op(&id);
    assert_eq!(task.delivery, Delivery::Delivered { at: 1_000, receipt: "seen-1".to_string() });
    assert_eq!(task.note, None);
    assert_eq!(rig.dispatcher("run-b").deliver_owed().unwrap(), Sweep::default(), "told once");
    assert_eq!(keys(&rig.parent.heard()), vec![id.report_key(0)]);
}

#[test]
fn a_task_that_is_taken_up_again_tells_its_next_result_under_a_key_of_its_own() {
    let rig = Rig::new("report-round");
    let (id, native) = rig.running("press-1");
    finish(&rig, "run-a", &native, Ending::Done, "the lexer is checked");
    rig.agents.set(&native, Standing::Resting(Some("the lexer is checked".to_string())));

    let followed = rig.dispatcher("run-a").follow_up(&FollowUp { id: &id, by: Actor::Person, press: "f-1", text: "now the printer" }, &rig.here()).unwrap();
    assert_eq!(followed, Followed::Sent { seq: 1 });
    let task = rig.op(&id);
    assert_eq!((task.phase, task.round, task.delivery.clone()), (Phase::Running, 1, Delivery::Owed));
    assert!(task.report.is_none(), "the next result is the next round's");

    let got = finish(&rig, "run-a", &native, Ending::Done, "the printer is checked");
    assert!(got.fresh);
    assert_eq!(got.told, Told::Delivered { receipt: "seen-2".to_string() });
    let heard = rig.parent.heard();
    assert_eq!(keys(&heard), vec![id.report_key(0), id.report_key(1)]);
    assert_eq!(heard.iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), vec!["the lexer is checked", "the printer is checked"]);
    assert_eq!(rig.op(&id).delivery, Delivery::Delivered { at: 1_000, receipt: "seen-2".to_string() });
}

#[test]
fn a_telling_that_a_restart_cut_short_is_not_told_again_by_itself() {
    let rig = Rig::new("report-cut");
    let (id, native) = rig.running("press-1");
    // The run that was telling the result stopped after it marked the telling and before the conversation had it.
    rig.world
        .tasks
        .change(|book, now| {
            book.finish(&id, Ending::Done, "all of it is checked", now, None)?;
            book.claim_delivery(&id, "run-lost", now)?;
            Ok(())
        })
        .unwrap();
    assert!(matches!(rig.op(&id).delivery, Delivery::Sending { .. }));

    // The same run asking again is told that it is being told; another run does not tell it on top.
    assert_eq!(rig.dispatcher("run-lost").deliver(&id).unwrap(), Told::Busy);
    assert_eq!(rig.dispatcher("run-lost").restore().unwrap().undelivered, Vec::<OperationId>::new(), "a run that is telling it has not stopped");

    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.undelivered, vec![id.clone()], "the conversation has nothing under that key");
    assert!(restored.delivered.is_empty());
    assert!(matches!(rig.op(&id).delivery, Delivery::Unproven { .. }));
    assert!(matches!(rig.dispatcher("run-b").deliver(&id).unwrap(), Told::Unproven { .. }));
    assert_eq!(rig.dispatcher("run-b").deliver_owed().unwrap(), Sweep::default(), "nothing tells it by itself");
    assert!(rig.parent.heard().is_empty());
    assert_eq!(rig.op(&id).child.map(|child| child.native), Some(native), "the Thread that has the rest is still the task's");

    // A person says it did not arrive: it is owed again, and told once, under the same key.
    rig.dispatcher("run-b").settle_delivery(&id, false).unwrap();
    rig.dispatcher("run-b").settle_delivery(&id, false).unwrap();
    assert_eq!(rig.op(&id).delivery, Delivery::Owed);
    assert_eq!(rig.dispatcher("run-b").deliver_owed().unwrap(), Sweep { delivered: vec![id.clone()], ..Sweep::default() });
    assert_eq!(keys(&rig.parent.heard()), vec![id.report_key(0)]);
}

#[test]
fn a_person_can_say_that_a_result_whose_telling_could_not_be_proven_arrived() {
    let rig = Rig::new("report-said");
    let (id, native) = rig.running("press-1");
    rig.parent.script([Reply::LostBefore("the connection broke")]);
    let got = finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    assert!(matches!(got.told, Told::Unproven { .. }), "{got:?}");
    assert!(rig.parent.heard().is_empty());

    rig.dispatcher("run-a").settle_delivery(&id, true).unwrap();
    rig.dispatcher("run-a").settle_delivery(&id, true).unwrap();
    assert_eq!(rig.op(&id).delivery, Delivery::Delivered { at: 1_000, receipt: "a person said it arrived".to_string() });
    assert_eq!(rig.dispatcher("run-a").deliver_owed().unwrap(), Sweep::default());
    assert!(rig.parent.heard().is_empty(), "it was not told on top of what the person said");
    let wrong = rig.dispatcher("run-a").settle_delivery(&id, false).unwrap_err();
    assert!(matches!(wrong, Refused::Fault(Fault::Choice(_))), "{wrong}");
}

#[test]
fn a_telling_whose_answer_was_lost_is_proven_by_the_conversation_that_has_it() {
    let rig = Rig::new("report-lost-after");
    let (id, native) = rig.running("press-1");
    rig.parent.script([Reply::LostAfter("the connection broke after the notice")]);
    let got = finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    assert!(matches!(got.told, Told::Unproven { .. }), "{got:?}");
    assert_eq!(rig.parent.heard().len(), 1, "it did arrive");
    assert!(matches!(rig.op(&id).delivery, Delivery::Unproven { .. }));
    assert_eq!(rig.dispatcher("run-a").deliver_owed().unwrap(), Sweep::default(), "it is not told again on a guess");
    assert_eq!(rig.parent.heard().len(), 1);

    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.delivered, vec![id.clone()]);
    assert!(restored.undelivered.is_empty());
    assert_eq!(rig.op(&id).delivery, Delivery::Delivered { at: 1_000, receipt: "seen-1".to_string() });
    assert_eq!(rig.parent.heard().len(), 1, "looking told nothing");
}

#[test]
fn a_conversation_that_cannot_be_asked_leaves_the_telling_to_a_person() {
    let rig = Rig::new("report-blind");
    let (id, native) = rig.running("press-1");
    rig.parent.script([Reply::LostAfter("the connection broke after the notice")]);
    finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    rig.parent.blind(true);
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.undelivered, vec![id.clone()]);
    assert!(matches!(rig.op(&id).delivery, Delivery::Unproven { .. }));
    assert_eq!(rig.dispatcher("run-b").deliver_owed().unwrap(), Sweep::default());
    assert_eq!(rig.parent.heard().len(), 1);
}

#[test]
fn tasks_that_end_in_any_order_are_told_each_to_its_own_conversation_under_its_own_key() {
    let rig = Rig::new("report-order");
    let (first, first_thread) = running_for(&rig, "parent-1", "press-1");
    let (second, second_thread) = running_for(&rig, "parent-1", "press-2");
    let (other, other_thread) = running_for(&rig, "parent-2", "press-3");

    // The last to start ends first, and the conversation of the first two is closed meanwhile.
    rig.parent.close("parent-1", true);
    assert!(matches!(finish(&rig, "run-a", &other_thread, Ending::Done, "the other is done").told, Told::Delivered { .. }));
    assert!(matches!(finish(&rig, "run-a", &second_thread, Ending::Blocked, "the second needs a file").told, Told::Waiting { .. }));
    assert!(matches!(finish(&rig, "run-a", &first_thread, Ending::Done, "the first is done").told, Told::Waiting { .. }));
    assert_eq!(rig.parent.heard().iter().map(|one| one.to.as_str()).collect::<Vec<_>>(), vec!["parent-2"]);

    // A conversation that refuses is asked once in a pass, and not again for its other results.
    let before = rig.parent.refusals();
    let sweep = rig.dispatcher("run-b").deliver_owed().unwrap();
    assert_eq!(sweep.waiting.len(), 2);
    assert!(sweep.delivered.is_empty());
    assert_eq!(rig.parent.refusals(), before + 1);

    rig.parent.close("parent-1", false);
    let sweep = rig.dispatcher("run-b").deliver_owed().unwrap();
    assert_eq!(sweep.delivered.len(), 2, "{sweep:?}");
    assert!(sweep.delivered.contains(&first) && sweep.delivered.contains(&second));

    let heard = rig.parent.heard();
    assert_eq!(heard.len(), 3);
    for (task, to, text) in [(&other, "parent-2", "the other is done"), (&first, "parent-1", "the first is done"), (&second, "parent-1", "the second needs a file")] {
        let told: Vec<&Heard> = heard.iter().filter(|one| one.key == task.report_key(0)).collect();
        assert_eq!(told.len(), 1, "each result is told once");
        assert_eq!((told[0].to.as_str(), told[0].text.as_str()), (to, text));
    }
    assert_eq!(rig.dispatcher("run-b").deliver_owed().unwrap(), Sweep::default());
    assert_eq!(rig.parent.heard().len(), 3);
}

#[test]
fn a_result_that_was_told_stays_told_through_a_restart() {
    let rig = Rig::new("report-restart");
    let (id, native) = rig.running("press-1");
    finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    let before = rig.op(&id);

    for run in ["run-b", "run-c"] {
        let restored = rig.dispatcher(run).restore().unwrap();
        assert!(restored.delivered.is_empty() && restored.undelivered.is_empty());
        assert_eq!(rig.dispatcher(run).deliver_owed().unwrap(), Sweep::default());
        let again = finish(&rig, run, &native, Ending::Done, "all of it is checked");
        assert_eq!((again.fresh, again.told), (false, Told::Already { receipt: "seen-1".to_string() }));
    }
    assert_eq!(rig.op(&id), before);
    assert_eq!(rig.parent.heard().len(), 1);
}

#[test]
fn presses_of_one_telling_at_one_moment_tell_it_once() {
    let rig = Rig::new("report-race");
    let (id, native) = rig.running("press-1");
    rig.parent.close("parent-1", true);
    finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    rig.parent.close("parent-1", false);

    let told: Vec<Told> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(|| rig.dispatcher("run-a").deliver(&id).unwrap())).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert_eq!(told.iter().filter(|one| matches!(one, Told::Delivered { .. })).count(), 1, "{told:?}");
    for one in &told {
        assert!(matches!(one, Told::Delivered { .. } | Told::Already { .. } | Told::Busy), "{one:?}");
    }
    assert_eq!(rig.parent.heard().len(), 1);
    assert!(matches!(rig.op(&id).delivery, Delivery::Delivered { .. }));
}

#[test]
fn a_result_that_nobody_needs_is_let_go_of_and_a_task_that_is_given_up_ends_without_one() {
    let rig = Rig::new("report-let-go");
    let (owed, native) = rig.running("press-1");
    rig.parent.close("parent-1", true);
    finish(&rig, "run-a", &native, Ending::Done, "all of it is checked");
    rig.dispatcher("run-a").drop_delivery(&owed).unwrap();
    rig.dispatcher("run-a").drop_delivery(&owed).unwrap();
    let task = rig.op(&owed);
    assert_eq!(task.delivery, Delivery::Dropped { at: 1_000 });
    assert!(!task.owes_delivery() && task.is_settled());
    rig.parent.close("parent-1", false);
    assert_eq!(rig.dispatcher("run-a").deliver_owed().unwrap(), Sweep::default());
    assert!(matches!(rig.dispatcher("run-a").deliver(&owed).unwrap_err(), Refused::Fault(Fault::Choice(_))));
    assert!(rig.parent.heard().is_empty());

    // A told result cannot be let go of, and a result that does not exist has nothing to drop.
    let (told, other) = rig.running("press-2");
    finish(&rig, "run-a", &other, Ending::Done, "the second is checked");
    assert!(matches!(rig.dispatcher("run-a").drop_delivery(&told).unwrap_err(), Refused::Fault(Fault::Choice(_))));
    let (running, _) = rig.running("press-3");
    assert!(matches!(rig.dispatcher("run-a").drop_delivery(&running).unwrap_err(), Refused::Fault(Fault::Phase { .. })));

    // A stopped task that will not be gone on with is let go of: it ends, with no result to tell, and what it did stays where it is.
    let (stopped, stopped_thread) = rig.running("press-4");
    rig.dispatcher("run-a").stop(&stopped, Actor::Person).unwrap();
    let foreign = parent("parent-2");
    assert!(matches!(rig.dispatcher("run-a").give_up(&stopped, Actor::Parent(&foreign)).unwrap_err(), Refused::ForeignThread));
    assert_eq!(rig.op(&stopped).phase, Phase::Interrupted);
    rig.dispatcher("run-a").give_up(&stopped, Actor::Person).unwrap();
    let task = rig.op(&stopped);
    assert_eq!((task.phase, task.outcome, task.reason), (Phase::Ended, Some(Outcome::Stopped), None));
    assert!(task.report.is_none() && !task.owes_delivery(), "there is no result that anybody is owed");
    assert_eq!(task.child.map(|child| child.native), Some(stopped_thread));
    assert!(matches!(rig.dispatcher("run-a").deliver(&stopped).unwrap_err(), Refused::Fault(Fault::Phase { .. })));
    assert_eq!(rig.parent.heard().len(), 1, "only the second result was ever told");
}

#[test]
fn only_a_thread_of_a_task_that_runs_can_end_it() {
    let rig = Rig::new("report-refused");
    let (stopped, stopped_thread) = rig.running("press-1");
    rig.dispatcher("run-a").stop(&stopped, Actor::Person).unwrap();
    let late = rig.dispatcher("run-a").finished(&child(&stopped_thread), &done("late words")).unwrap_err();
    assert!(matches!(late, Refused::Fault(Fault::Phase { .. })), "{late}");
    assert_eq!(rig.op(&stopped).phase, Phase::Interrupted, "a Thread that was stopped does not end its task by its late words");

    let nothing = rig.dispatcher("run-a").finished(&child("no-such-thread"), &done("words")).unwrap_err();
    assert!(matches!(nothing, Refused::NotATasksThread), "{nothing}");
    let own = rig.dispatcher("run-a").finished(&super::record::Link { host: String::new(), agent: "claude".to_string(), thread: "parent-1".to_string() }, &done("words")).unwrap_err();
    assert!(matches!(own, Refused::NotATasksThread), "the conversation that handed a task out is not a task");
    let elsewhere = super::record::Link { host: "other-computer".to_string(), ..child(&stopped_thread) };
    assert!(matches!(rig.dispatcher("run-a").finished(&elsewhere, &done("words")).unwrap_err(), Refused::NotATasksThread));

    let waiting = rig.waiting("press-2");
    assert!(matches!(rig.dispatcher("run-a").deliver(&waiting).unwrap_err(), Refused::Fault(Fault::Phase { .. })), "a task that has not ended has no result to tell");
    assert!(rig.parent.heard().is_empty());
}

#[test]
fn an_end_withdraws_the_questions_the_task_still_had_and_an_unproven_stop_ends_with_the_end() {
    let rig = Rig::new("report-asks");
    let (asking, native) = rig.running("press-1");
    rig.asking(&native, "req-1", AskKind::Question);
    assert_eq!(rig.op(&asking).phase, Phase::NeedsAnswer);
    let got = finish(&rig, "run-a", &native, Ending::Blocked, "I could not wait for the answer.");
    assert!(got.fresh);
    let task = rig.op(&asking);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Blocked)));
    assert!(matches!(task.asks[0].state, AskState::Withdrawn { .. }), "nobody is left to be answered");
    assert!(rig.book().questions_for(&parent("parent-1")).is_empty());

    let (stopping, thread) = rig.running("press-2");
    rig.agents.script_stop([Reply::LostBefore("the connection broke")]);
    rig.dispatcher("run-a").stop(&stopping, Actor::Person).unwrap_err();
    assert_eq!((rig.op(&stopping).phase, rig.op(&stopping).reason), (Phase::Uncertain, Some(Reason::StopUnproven)));
    let got = finish(&rig, "run-a", &thread, Ending::Done, "it was done before the stop came");
    assert!(got.fresh && matches!(got.told, Told::Delivered { .. }), "{got:?}");
    let task = rig.op(&stopping);
    assert_eq!((task.phase, task.outcome, task.reason), (Phase::Ended, Some(Outcome::Done), None));
    assert!(task.stopping.is_none());
}

#[test]
fn delayed_results_cannot_close_a_follow_up_or_acknowledge_its_delivery() {
    let rig = Rig::new("report-reopen");
    let (id, native) = rig.running("first");
    let (other, sibling) = running_for(&rig, "parent-2", "other");
    let first = id.report_key(0);
    let next = id.report_key(1);
    let end = End { how: Ending::Done, words: "first" };
    let run = rig.dispatcher("before");
    run.finished_for(&child(&native), &first, &end).unwrap();
    rig.agents.set(&native, Standing::Resting(Some("first".into())));
    let follow = FollowUp { id: &id, by: Actor::Person, press: "next", text: "continue" };
    run.follow_up(&follow, &rig.here()).unwrap();

    let restarted = rig.dispatcher("after");
    restarted.restore().unwrap();
    let active = rig.op(&id);
    assert!(restarted.finished_for(&child(&native), &first, &end).is_err());
    assert!(restarted.finished_for(&child(&sibling), &next, &end).is_err());
    assert_eq!(rig.op(&id), active);
    assert_eq!(rig.op(&other).phase, Phase::Running);

    rig.parent.close(&active.caller.thread, true);
    let result = End { how: Ending::Done, words: "second" };
    assert!(matches!(restarted.finished_for(&child(&native), &next, &result).unwrap().told, Told::Waiting { .. }));
    assert!(!restarted.finished_for(&child(&native), &next, &result).unwrap().fresh);
    rig.world.tasks.change(|book, now| {
        book.claim_delivery(&id, "after", now)?;
        Ok(())
    }).unwrap();
    assert!(matches!(rig.op(&id).delivery, Delivery::Sending { .. }));
    rig.parent.close(&active.caller.thread, false);
    let reopened = rig.dispatcher("reopened");
    reopened.restore_window().unwrap();
    assert_eq!(reopened.deliver_owed().unwrap().delivered, vec![id.clone()]);
    assert_eq!(reopened.deliver_owed().unwrap(), Sweep::default());
    assert_eq!(keys(&rig.parent.heard()), vec![first, next]);
    assert_eq!(rig.agents.seen().len(), 2);
    assert_eq!(rig.agents.messages().len(), 1);
}

#[test]
fn a_confirmed_stop_is_replayable_only_for_the_interrupted_task() {
    let rig = Rig::new("report-cancel");
    let (id, native) = rig.running("first");
    let (other, _) = rig.running("other");
    let run = rig.dispatcher("first");
    run.stop(&id, Actor::Person).unwrap();
    let stopped = rig.op(&id);
    let row = super::report::stopped_row(&stopped).unwrap();
    assert_eq!(row, (id.stop_key(stopped.stops), child(&native)));
    assert_ne!(row.0, id.report_key(stopped.round));
    assert!(super::report::stopped_row(&rig.op(&other)).is_none());
    for name in ["second", "third"] {
        let next = rig.dispatcher(name);
        next.restore_window().unwrap();
        assert_eq!(super::report::stopped_row(&rig.op(&id)), Some(row.clone()));
        assert!(next.finished_for(&child(&native), &id.report_key(stopped.round), &done("late")).is_err());
    }
    assert!(rig.parent.heard().is_empty());
    assert_eq!(rig.agents.stops().len(), 1);
    assert_eq!(rig.agents.seen().len(), 2);
}

#[test]
fn an_old_parent_reply_cannot_acknowledge_the_next_notice_in_flight() {
    use super::ports::{Failed, Notice, Parent};
    use super::store::Tasks;

    struct Delayed<'a>(&'a Tasks);
    impl Parent for Delayed<'_> {
        fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed> {
            // The first window disappears after inserting its row. Another
            // window proves it arrived and starts telling the next result.
            self.0.change(|book, now| {
                let id = notice.task;
                assert!(book.delivery_cut_short(id, "new", now)?);
                book.delivered(id, "verified", now)?;
                book.claim_follow(id, "new", "continued", "continue", now)?;
                book.follow_sent(id, "continued", now)?;
                book.finish(id, Ending::Done, "next", now, None)?;
                book.claim_delivery(id, "new", now)?;
                Ok(())
            }).unwrap();
            Ok("late".into())
        }
    }

    let rig = Rig::new("report-late-reply");
    let (id, native) = rig.running("first");
    let parent = Delayed(&rig.world.tasks);
    let old = rig.dispatcher("old").reporting_to(&parent);
    let got = old.finished_for(&child(&native), &id.report_key(0), &done("first"));
    assert!(matches!(got, Err(Refused::Fault(Fault::NotClaimed(_)))));
    let current = rig.op(&id);
    assert_eq!(current.round, 1);
    assert!(matches!(current.delivery, Delivery::Sending { run, .. } if run == "new"));
    assert_eq!(rig.agents.seen().len(), 1);
}

#[test]
fn an_ambiguous_worker_cannot_finish_or_replay_until_the_conflict_is_removed() {
    let rig = Rig::new("ambiguous-return");
    let (left, native) = running_for(&rig, "west", "compile");
    let (right, _) = running_for(&rig, "east", "inspect");
    let mut book = rig.book();
    let sibling = book.slot(&right).unwrap();
    let original = book.operations[sibling].child.clone();
    book.operations[sibling].child.as_mut().unwrap().native = native.clone();
    let key = left.report_key(0);
    let at = book.get(&left).unwrap().changed;
    assert_eq!(book.finish(&left, Ending::Failed, "ambiguous", at, None), Err(super::Fault::ChildTaken));
    assert!(book.get(&left).unwrap().report.is_none());
    assert_eq!(book.claim_stop(&left, "halt", at), Err(super::Fault::ChildTaken));
    assert_eq!(book.claim_follow(&left, "reply", "inspect-again", "Check the diagnostics", at), Err(super::Fault::ChildTaken));
    book.operations[sibling].child = original.clone();
    book.finish(&left, Ending::Failed, "worker unavailable", at, None).unwrap();
    book.operations[sibling].child.as_mut().unwrap().native = native;
    assert_eq!(book.claim_delivery(&left, "replay", at), Err(super::Fault::ChildTaken));
    assert_eq!(book.get(&left).unwrap().delivery, Delivery::Owed);
    book.operations[sibling].child = original;
    let super::deliver::DeliveryClaim::Tell(notice) = book.claim_delivery(&left, "retry", at).unwrap() else { panic!() };
    assert_eq!(notice.to, parent("west"));
    assert_eq!(notice.key, key);
    book.delivered(&left, "accepted", at).unwrap();
    assert!(matches!(book.claim_delivery(&left, "restart", at), Ok(super::deliver::DeliveryClaim::Already { .. })));
}

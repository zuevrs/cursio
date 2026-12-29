//! What an assistant's background work did, as the rows that a person reads next to its decisions. The rows are made from the receipts and tasks that are kept, so these tests run a whole path on the
//! stand-ins of `fixtures.rs` (no agent is asked), then ask for the rows: what each wake came to, what it cost where anyone said so, where its Thread is, and that the same files make the same rows
//! after a restart. Every call of `Rig::run` is one run of the program.

use super::driver::{Stepped, Woke};
use super::fixtures::{How, Rig, T0, someone};
use super::history::{MOST_ROWS, newest, outcome_of, outcome_of_task, rows};
use super::notice::NoticeKind;
use super::record::{Quota, Skip, Spent, Stage, TriggerId};
use crate::assistant_memory::history::{Kind, Outcome, Row, Spend, Why};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::phase::{Outcome as Ended, Phase};
use crate::assistant_tasks::record::{Access, Operation};

const HOUR: i64 = 3_600;

/// A trigger that was tried by hand and switched on at `T0`, with limits that do not get in the way of a test that goes through many runs.
fn armed(rig: &Rig, when: &str) -> TriggerId {
    let id = rig.trigger_with(when, Access::Read, Quota { per_day: 12, at_once: 1, minutes: 30 });
    rig.run(|process| rig.arm(process, &id, T0));
    id
}

fn stepped(rig: &Rig, now: i64) -> Stepped {
    rig.run(|process| process.driver.step(now))
}

/// The numbers of the runs that a step started.
fn started(step: &Stepped) -> Vec<u64> {
    step.woke.iter().filter_map(|(_, woke)| if let Woke::Started { n } = woke { Some(*n) } else { None }).collect()
}

/// The history of the assistant, from the files as they are now.
fn history(rig: &Rig) -> Vec<Row> {
    let book = rig.book();
    let tasks = rig.world.tasks.read();
    rows(&book, tasks.all(), &rig.world.people.read(), &rig.world.owner)
}

fn row_of<'a>(rows: &'a [Row], id: &TriggerId, n: u64) -> &'a Row {
    let wanted = format!("run:{id}:{n}");
    rows.iter().find(|row| row.id == wanted).unwrap_or_else(|| panic!("no row {wanted} in {rows:?}"))
}

#[test]
fn every_wake_is_told_as_one_of_six_things_and_a_look_that_found_nothing_is_no_failure() {
    let table = [
        (Stage::Claimed, None, Kind::Worked),
        (Stage::Running, None, Kind::Worked),
        (Stage::Finished, None, Kind::Worked),
        (Stage::Waiting, None, Kind::WaitingForYou),
        (Stage::NeedsYou, None, Kind::WaitingForYou),
        (Stage::Blocked, None, Kind::WaitingForYou),
        (Stage::Unproven, None, Kind::WaitingForYou),
        (Stage::Failed, None, Kind::Failed),
        (Stage::TimedOut, None, Kind::Failed),
        (Stage::Stopped, None, Kind::Stopped),
        (Stage::Interrupted, None, Kind::Stopped),
        (Stage::Offline, None, Kind::Unavailable),
        (Stage::Skipped, None, Kind::Unchanged),
        (Stage::Skipped, Some(Skip::Coalesced), Kind::Unchanged),
        (Stage::Skipped, Some(Skip::Missed), Kind::Unavailable),
        (Stage::Skipped, Some(Skip::Busy), Kind::Unavailable),
        (Stage::Skipped, Some(Skip::Limit), Kind::Unavailable),
        (Stage::Skipped, Some(Skip::Agent), Kind::Unavailable),
        (Stage::Skipped, Some(Skip::Budget), Kind::Unavailable),
        (Stage::Skipped, Some(Skip::Trouble), Kind::Unavailable),
        (Stage::Skipped, Some(Skip::Scope), Kind::Unavailable),
        (Stage::Skipped, Some(Skip::Changed), Kind::Unavailable),
    ];
    for (stage, skip, kind) in table {
        assert_eq!(outcome_of(stage, skip).kind(), kind, "{stage:?} {skip:?}");
    }
    for (outcome, asks) in [
        (Outcome::Finished, true),
        (Outcome::Waiting, true),
        (Outcome::Failed, true),
        (Outcome::TimedOut, true),
        (Outcome::Unsure, true),
        (Outcome::Running, false),
        (Outcome::Stopped, false),
        (Outcome::Asleep, false),
        (Outcome::Offline, false),
        (Outcome::Unchanged, false),
        (Outcome::Left(Why::Busy), false),
        (Outcome::Left(Why::Limit), false),
    ] {
        assert_eq!(outcome.asks_the_person(), asks, "{outcome:?}: only a result, a question and a run that cannot be told are for a person");
    }
    for skip in [Skip::Busy, Skip::Limit, Skip::Missed, Skip::Coalesced, Skip::Agent, Skip::Budget, Skip::Trouble, Skip::Scope, Skip::Changed] {
        assert!(!outcome_of(Stage::Skipped, Some(skip)).words().is_empty(), "{skip:?} says why in words");
    }
}

#[test]
fn what_a_task_came_to_is_told_in_the_same_words_as_what_a_wake_came_to() {
    let table = [
        (Phase::Proposed, None, Outcome::Waiting),
        (Phase::Waiting, None, Outcome::Waiting),
        (Phase::NeedsAnswer, None, Outcome::Waiting),
        (Phase::Running, None, Outcome::Running),
        (Phase::Interrupted, None, Outcome::Stopped),
        (Phase::Uncertain, None, Outcome::Unsure),
        (Phase::Ended, Some(Ended::Done), Outcome::Finished),
        (Phase::Ended, Some(Ended::Blocked), Outcome::Waiting),
        (Phase::Ended, Some(Ended::Failed), Outcome::Failed),
        (Phase::Ended, Some(Ended::Stopped), Outcome::Stopped),
        (Phase::Ended, Some(Ended::Withdrawn), Outcome::Stopped),
        (Phase::Ended, Some(Ended::Dropped), Outcome::Stopped),
        (Phase::Ended, None, Outcome::Stopped),
    ];
    for (phase, ended, outcome) in table {
        assert_eq!(outcome_of_task(phase, ended), outcome, "{phase:?} {ended:?}");
    }
}

#[test]
fn a_wake_is_one_row_with_what_it_cost_where_it_was_said_and_the_way_back_to_its_thread() {
    let rig = Rig::new("history-rows");
    let id = armed(&rig, "every 1h");
    let said = Spent { tokens: Some(1_200), micro_usd: Some(30) };
    rig.costs.say(Some(said));
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    stepped(&rig, T0 + HOUR + 10);
    rig.costs.say(None);
    assert_eq!(started(&stepped(&rig, T0 + 2 * HOUR)), vec![3]);
    rig.end(&rig.task_of(&id, 3), How::Done("fine"));
    stepped(&rig, T0 + 2 * HOUR + 10);

    let rows = history(&rig);
    let order: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
    assert_eq!(order, vec![format!("run:{id}:3"), format!("run:{id}:2"), format!("run:{id}:1")], "the newest first");
    let two = row_of(&rows, &id, 2);
    assert_eq!((two.outcome, two.what.as_str(), two.repeats), (Outcome::Finished, "Watch the build", 0));
    assert_eq!(two.spend, Spend::Reported { tokens: Some(1_200), micro_usd: Some(30) });
    assert_eq!(row_of(&rows, &id, 3).spend, Spend::Unknown, "a model was asked and nobody said what it cost: that is not none");
    assert_eq!(row_of(&rows, &id, 1).spend, Spend::Unknown, "the trial's agent said nothing either");
    let source = two.source.clone().expect("a run whose Thread was started goes back to it");
    assert_eq!((source.agent.as_str(), source.thread.as_str(), source.host.as_str()), ("codex", "thread-2", ""));
    assert_eq!(source.task, Some(rig.task_of(&id, 2).to_string()));
    assert_eq!(source.message, None, "the Thread, and never one of its messages");
    assert_eq!(two.trigger, Some(id.to_string()));
    assert_eq!(history(&rig), rows, "the same files, the same rows");
}

#[test]
fn the_project_history_only_adds_its_own_wakes_without_a_task() {
    let rig = Rig::new("history-project");
    let id = armed(&rig, "every 1h");
    assert_eq!(stepped(&rig, T0 + 36 * HOUR + 1_800).missed, 1);
    let book = rig.book();
    let tasks = rig.world.tasks.read();
    let people = rig.world.people.read();
    let runs = |project| super::history::project_runs(&book, tasks.all(), &people, &rig.world.owner, project);
    let project = &book.get(&id).unwrap().project;
    let other = crate::assistants::id::ProjectId::of("", std::path::Path::new("/another-project"));
    assert!(runs(&other).is_empty());
    let here = runs(project);
    assert_eq!(here.len(), 1, "the trial already has a task");
    assert_eq!(row_of(&here, &id, 2).outcome, Outcome::Asleep);
    assert_eq!(history(&rig).len(), 2, "the full journal still includes both runs");
}

#[test]
fn a_day_of_sleep_and_events_that_were_left_say_why_cost_nothing_and_are_never_told() {
    let rig = Rig::new("history-left");
    let id = armed(&rig, "every 1h");
    let asked = rig.agents.asked();
    // The computer was off for a day and a half: one line, and no catch-up.
    assert_eq!(stepped(&rig, T0 + 36 * HOUR + 1_800).missed, 1);
    // The next moment finds that no grant covers the run: it waits for a yes, and what comes after it is left.
    rig.grants.refuse("no grant lets this assistant hand work to another agent yet");
    let waiting = stepped(&rig, T0 + 37 * HOUR);
    assert!(matches!(waiting.woke.as_slice(), [(_, Woke::Waiting { n: 3, .. })]), "{waiting:?}");
    for k in 38..=40 {
        stepped(&rig, T0 + k * HOUR);
    }
    assert_eq!(rig.agents.asked(), asked, "none of it asked a model");

    let rows = history(&rig);
    assert_eq!(rows.len(), 4, "the trial, a sleep, a wait for a yes and the moments left behind it: {rows:?}");
    let slept = row_of(&rows, &id, 2);
    assert_eq!((slept.outcome, slept.outcome.kind(), slept.spend), (Outcome::Asleep, Kind::Unavailable, Spend::NoRequest));
    assert!(slept.source.is_none() && !slept.outcome.asks_the_person());
    let waits = row_of(&rows, &id, 3);
    assert_eq!((waits.outcome, waits.outcome.kind(), waits.spend), (Outcome::Waiting, Kind::WaitingForYou, Spend::NoRequest));
    assert!(waits.source.is_none(), "nothing was started, so there is no Thread to go to");
    let left = row_of(&rows, &id, 4);
    assert_eq!((left.outcome, left.outcome.kind(), left.spend, left.repeats), (Outcome::Left(Why::Busy), Kind::Unavailable, Spend::NoRequest, 2));

    let told = rig.run(|process| process.driver.notices(32));
    assert!(told.iter().any(|notice| notice.n == Some(3) && notice.kind == NoticeKind::Decision), "the run that waits for a yes is told: {told:?}");
    for notice in &told {
        let n = notice.n.expect("no pause was made, so every notice is about a run");
        assert!(row_of(&rows, &id, n).outcome.asks_the_person(), "{notice:?} is told, and its row says it asks nothing");
    }
    assert!(told.iter().all(|notice| notice.n != Some(2) && notice.n != Some(4)), "a sleep and an event that was left are never told");
}

#[test]
fn the_same_files_make_the_same_rows_after_a_restart_and_a_run_keeps_its_row_whatever_comes_of_it() {
    let rig = Rig::new("history-restart");
    let id = armed(&rig, "every 1h");
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    let going = history(&rig);
    assert_eq!(going.len(), 2);
    let two = row_of(&going, &id, 2).clone();
    assert_eq!((two.outcome, two.spend), (Outcome::Running, Spend::Unknown));
    rig.run(|process| process.driver.settle(T0 + HOUR + 5));
    assert_eq!(history(&rig), going, "a restart changes nothing that was kept, and so nothing of the rows");
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    stepped(&rig, T0 + HOUR + 10);
    let done = history(&rig);
    assert_eq!(done.len(), 2, "a run is one row, whatever it comes to");
    let again = row_of(&done, &id, 2);
    assert_eq!((again.id.as_str(), again.outcome), (two.id.as_str(), Outcome::Finished));
    assert_eq!(again.source, two.source, "and the same Thread");
}

#[test]
fn a_scheduled_run_never_collects_another_assistants_reply_after_a_restart() {
    let rig = Rig::new("history-wrong-owner");
    let id = armed(&rig, "every 1h");
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    let task = rig.task_of(&id, 2);
    rig.end(&task, How::Done("private result"));
    rig.edit_task(&task, |op| op.owner = someone());

    stepped(&rig, T0 + HOUR + 10);
    let list = history(&rig);
    let run = row_of(&list, &id, 2);
    assert_eq!(run.outcome, Outcome::Unsure);
    assert!(!run.because.contains("private result"));
    assert!(run.source.is_none());

    // The matching task can still be recovered without starting it again.
    rig.edit_task(&task, |op| op.owner = rig.world.owner.clone());
    stepped(&rig, T0 + HOUR + 20);
    let list = history(&rig);
    let run = row_of(&list, &id, 2);
    assert_eq!(run.outcome, Outcome::Finished);
    assert_eq!(run.because, "private result");
    assert!(run.source.is_some());
    assert_eq!(rig.agents.asked(), 2);
}

#[test]
fn a_row_goes_to_a_thread_only_where_the_task_is_the_assistants_own_and_was_started() {
    let rig = Rig::new("history-source");
    let id = armed(&rig, "every 1h");
    assert!(history(&rig)[0].source.is_some());
    rig.edit_task(&rig.task_of(&id, 1), |task| task.owner = someone());
    let after = history(&rig);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].source, None, "a Thread of another assistant is never offered, whatever the receipt says");
    let book = rig.book();
    let tasks = rig.world.tasks.read();
    assert!(rows(&book, tasks.all(), &rig.world.people.read(), &someone()).is_empty(), "and one assistant's history has nothing of another's");
}

#[test]
fn a_row_leads_to_its_thread_only_while_the_assistant_answers_for_the_task_by_the_project_it_was_made_in() {
    let rig = Rig::new("history-allowance");
    let id = armed(&rig, "every 1h");
    let task_id = rig.task_of(&id, 1);
    let project = rig.task(&task_id).project;
    let (people, owner) = (&rig.world.people, &rig.world.owner);
    let seen = || people.read().get(owner).unwrap().revision;
    let before = history(&rig);
    assert!(before[0].source.is_some(), "while the Project is allowed the row leads to the Thread");

    // The Project is taken back: the row stays, as what happened, and leads nowhere.
    people.revoke_project(owner, seen(), &project).unwrap();
    let taken_back = history(&rig);
    assert_eq!((taken_back.len(), taken_back[0].id.as_str(), taken_back[0].outcome), (1, before[0].id.as_str(), before[0].outcome));
    assert_eq!(taken_back[0].source, None, "the Thread of a Project that was taken back is not offered");

    // It is allowed again, at 1000: a task made before (at 5) is not given back by the new allowance, and one made then is.
    people.allow_folder(owner, seen(), &rig.world.root).unwrap();
    rig.edit_task(&task_id, |task| task.made = 5);
    assert_eq!(history(&rig)[0].source, None, "what the first allowance covered is not given back by the second");
    rig.edit_task(&task_id, |task| task.made = 1_000);
    assert!(history(&rig)[0].source.is_some(), "a task of the allowance that stands leads to its Thread");

    // Put away the assistant answers for nothing, and the list is made again from the files as they are.
    people.archive(owner, seen()).unwrap();
    assert_eq!(history(&rig)[0].source, None);
}

#[test]
fn two_helpers_that_finish_at_once_are_two_rows_in_a_fixed_order_and_a_run_is_no_second_row() {
    let rig = Rig::new("history-helpers");
    let id = armed(&rig, "every 1h");
    let helpers: Vec<_> = rig.run(|process| (1..=2).map(|k| rig.helper(process, &format!("helper-{k}"))).collect());
    for helper in &helpers {
        rig.end(helper, How::Done("fine"));
    }
    rig.run(|process| process.driver.settle(T0 + 10));
    let rows = history(&rig);
    assert_eq!(rows.len(), 3, "the trial's run, and the two helpers: the task of a run is the run's row and no other");
    assert_eq!(rows[0].id, format!("run:{id}:1"), "newest first: the run was at T0, and the helpers' tasks were made by the task layer's own clock, long before");
    let mut ids: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3, "a row for each, and no two the same");
    for helper in &helpers {
        let row = rows.iter().find(|row| row.id == format!("task:{helper}")).unwrap_or_else(|| panic!("no row for {helper} in {rows:?}"));
        assert_eq!((row.outcome, row.what.as_str(), row.trigger.clone(), row.spend), (Outcome::Finished, "Help", None, Spend::Unknown));
        let source = row.source.clone().expect("a helper's Thread was started");
        assert_eq!((source.agent.as_str(), source.task), ("codex", Some(helper.to_string())));
    }
    assert_eq!(history(&rig), rows, "and the same order whenever it is asked");
}

#[test]
fn a_preview_that_was_taken_back_and_made_again_is_one_row_and_what_has_no_replacement_keeps_its_own() {
    let rig = Rig::new("history-replaced");
    let helpers: Vec<_> = rig.run(|process| (1..=3).map(|k| rig.helper(process, &format!("helper-{k}"))).collect());
    let (first, second, alone) = (helpers[0].clone(), helpers[1].clone(), helpers[2].clone());
    // The records of a preview that was changed before it began: the first was taken back, and says that the second replaced it. The third was taken back and nothing replaced it.
    let taken_back = |task: &mut Operation| {
        task.phase = Phase::Ended;
        task.outcome = Some(Ended::Withdrawn);
    };
    rig.edit_task(&first, |task| {
        taken_back(task);
        task.replaced_by = Some(second.clone());
    });
    rig.edit_task(&alone, taken_back);
    rig.end(&second, How::Done("fine"));
    let rows = history(&rig);
    let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    assert!(!ids.contains(&format!("task:{first}").as_str()), "the preview that was taken back for another is no row of its own: {ids:?}");
    assert!(ids.contains(&format!("task:{second}").as_str()), "the one that stands is the row of that work");
    let kept = rows.iter().find(|row| row.id == format!("task:{alone}")).expect("a task that was taken back with nothing in its place is a row");
    assert_eq!(kept.outcome, outcome_of_task(Phase::Ended, Some(Ended::Withdrawn)), "and says that it was taken back");
    assert_eq!(rows.len(), 2);
    // A replacement that the file does not have is no proof: that task is a row as well.
    let missing = OperationId::parse(&format!("task-{:032x}", 99)).unwrap();
    rig.edit_task(&alone, |task| task.replaced_by = Some(missing));
    assert_eq!(history(&rig).len(), 2, "naming a task that is not there hides nothing");
    assert_eq!(rig.task(&first).replaced_by, Some(second), "the record of the first still says what replaced it");
}

#[test]
fn a_trigger_that_was_taken_away_leaves_its_rows_and_its_name_is_not_made_up() {
    let rig = Rig::new("history-deleted");
    let id = armed(&rig, "every 1h");
    let before = history(&rig);
    assert_eq!(before[0].what, "Watch the build");
    let revision = rig.book().get(&id).unwrap().revision;
    rig.world.triggers.change(|book| book.delete(&id, revision)).unwrap();
    let after = history(&rig);
    assert_eq!(after.len(), before.len(), "what it ran stays in the history");
    assert_eq!((after[0].id.as_str(), after[0].outcome, after[0].spend), (before[0].id.as_str(), before[0].outcome, before[0].spend));
    assert_eq!(after[0].what, "", "and it is not called what a trigger of that name was: nobody knows it any more");
}

#[test]
fn the_list_is_the_newest_rows_in_a_fixed_order_and_no_more_than_it_may_be() {
    let row = |k: i64, id: String| Row {
        id,
        at: k,
        what: String::new(),
        outcome: Outcome::Unchanged,
        because: String::new(),
        repeats: 0,
        spend: Spend::NoRequest,
        source: None,
        trigger: None,
        wake: None,
    };
    let many: Vec<Row> = (0..(MOST_ROWS as i64 + 50)).map(|k| row(k, format!("x{k}"))).collect();
    let kept = newest(many, MOST_ROWS);
    assert_eq!(kept.len(), MOST_ROWS);
    assert_eq!((kept[0].at, kept[MOST_ROWS - 1].at), (MOST_ROWS as i64 + 49, 50), "the newest are kept, and the oldest let go");
    let tied = newest(vec![row(5, "b".into()), row(5, "a".into()), row(9, "c".into())], 10);
    assert_eq!(tied.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), vec!["c", "a", "b"], "rows of one moment come in the order of their ids");
}

#[test]
fn separate_sleep_periods_survive_resume_and_clock_rollback_in_history() {
    let rig = Rig::new("sleep-periods");
    let id = armed(&rig, "every 1h");
    let due = T0 + 4 * HOUR;
    assert_eq!(stepped(&rig, due + 900).missed, 1);
    let first = rig.receipt(&id, 2);
    rig.run(|process| process.driver.pause(&id, due + 901)).unwrap();

    // The clock is corrected while paused. Both workers reopen the book.
    rig.run(|process| process.driver.resume(&id, due - HOUR)).unwrap();
    assert!(stepped(&rig, due).woke.is_empty());
    assert_eq!(rig.book().get(&id).unwrap().cursor.seq, 2);
    assert_eq!(stepped(&rig, due + HOUR + 900).missed, 1);
    assert_eq!(rig.receipt(&id, 2), first);
    let rows = history(&rig);
    for n in [2, 3] {
        assert_eq!(row_of(&rows, &id, n).outcome, Outcome::Asleep);
    }
    let next = due + 2 * HOUR;
    let status = rig.run(|process| process.driver.statuses(next - 1)).remove(0);
    assert_eq!(status.missed.unwrap().count, 1);
    assert_eq!(status.last.unwrap().n, 3);
    assert_eq!(started(&stepped(&rig, next)), vec![4]);
    assert!(stepped(&rig, next).woke.is_empty());
    rig.end(&rig.task_of(&id, 4), How::Done("completed"));
    assert_eq!(rig.run(|process| process.driver.settle(next + 1)), 1);
    assert_eq!(row_of(&history(&rig), &id, 4).outcome, Outcome::Finished);
    assert!(rig.run(|process| process.driver.statuses(next + 2)).remove(0).missed.is_none());
}

#[test]
fn interrupted_run_follows_only_its_original_thread_after_restart() {
    let rig = Rig::new("history-continue");
    let id = armed(&rig, "every 1h");
    let due = T0 + HOUR;
    assert_eq!(started(&stepped(&rig, due)), vec![2]);
    let task = rig.task_of(&id, 2);
    let original = rig.receipt(&id, 2);
    rig.edit_task(&task, |op| {
        op.phase = Phase::Interrupted;
        op.reason = Some(crate::assistant_tasks::phase::Reason::Gone);
    });
    stepped(&rig, due + 1);
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Interrupted);
    rig.edit_task(&task, |op| {
        op.phase = Phase::Running;
        op.reason = None;
        op.child.as_mut().unwrap().native = "another-thread".into();
    });
    stepped(&rig, due + 2);
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Interrupted);
    assert!(row_of(&history(&rig), &id, 2).source.is_none());

    rig.edit_task(&task, |op| op.child.as_mut().unwrap().native = original.native.clone().unwrap());
    stepped(&rig, due + 3);
    let resumed = rig.receipt(&id, 2);
    assert_eq!(resumed.stage, Stage::Running);
    assert_eq!(resumed.settled, None);
    assert_eq!(resumed.assistant, original.assistant);
    assert_eq!(resumed.task, original.task);
    assert_eq!(resumed.native, original.native);
    rig.end(&task, How::Done("completed"));
    stepped(&rig, due + 4);
    let list = history(&rig);
    let row = row_of(&list, &id, 2);
    assert_eq!(row.outcome, Outcome::Finished);
    assert_eq!(row.source.as_ref().unwrap().thread, original.native.unwrap());
    assert_eq!(rig.agents.asked(), 2);
}

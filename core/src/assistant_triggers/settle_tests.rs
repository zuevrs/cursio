//! What became of a start, what the task layer says of a run afterwards, and when failures pause a trigger.

use super::book::Book;
use super::claim::{Advance, Decision, Want};
use super::door::{Barred, Launched};
use super::fixtures::{ACCOUNT, T0, bare, bare_trigger, parent, someone, time_want, world};
use super::limits::Caps;
use super::record::{Cause, Pause, Quota, Receipt, Skip, Spent, Stage, Stand, State, TriggerId};
use super::settle::{CLAIM_GRACE, Update, Watched, follow};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::phase::{Outcome, Phase, Reason};
use crate::assistant_tasks::propose::Proposal;
use crate::assistant_tasks::record::{Access, AskState, Asked, Child, Kind, Link, Operation, Origin, Report};
use crate::assistants::id::ProjectId;
use std::path::Path;

fn plenty() -> Quota {
    Quota { per_day: 24, at_once: 3, minutes: 30 }
}

fn task_id(number: u128) -> OperationId {
    OperationId::parse(&format!("task-{number:032x}")).unwrap()
}

fn stand() -> Stand {
    Stand { host: String::new(), account: ACCOUNT.into(), agent: "codex".into(), model: None, project: ProjectId::of("", Path::new("/project")), folder: "/project".into() }
}

/// A task as the task layer writes it, waiting for a yes: the tests that follow set it to where they want it to stand. It is made once, and each test has a copy.
fn operation() -> Operation {
    static MADE: std::sync::OnceLock<Operation> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let world = world("settle");
        let people = world.people.read();
        let caller = parent("parent-1");
        let origin = Origin::Scheduled { automation: "trigger:test".into(), run: "1".into() };
        let ask = Proposal {
            owner: &world.owner,
            caller: &caller,
            origin: &origin,
            press: None,
            host: "",
            account: ACCOUNT,
            folder: &world.root,
            access: Access::Read,
            title: "Watch the build",
            packet: "Look at what changed.",
        };
        let id = world.tasks.propose(&people, &world.facts(), &Limits::default(), &ask).unwrap().id;
        world.tasks.read().get(&id).cloned().unwrap()
    })
    .clone()
}

fn running(mut op: Operation) -> Operation {
    op.phase = Phase::Running;
    op.child = Some(Child { native: "thread-1".into(), started: 1 });
    op
}

fn ended(mut op: Operation, outcome: Outcome) -> Operation {
    op = running(op);
    op.phase = Phase::Ended;
    op.outcome = Some(outcome);
    op
}

fn report(text: &str) -> Report {
    Report { kind: Kind::Result, text: text.into(), at: 1, link: Link { host: String::new(), agent: "codex".into(), thread: "thread-1".into() }, cut: false }
}

/// The receipt of the run 1 of a trigger that woke at a time, in the stage `stage`.
fn receipt(stage: Stage) -> Receipt {
    Receipt {
        trigger: TriggerId::fresh(|_| false).unwrap(),
        assistant: someone(),
        n: 1,
        at: T0 + 3600,
        cause: Cause::Time { due: T0 + 3600 },
        key: "time:1".into(),
        stage,
        skip: None,
        why: String::new(),
        task: None,
        native: None,
        settled: None,
        spent: None,
        repeats: 0,
        told_decision: false,
        told_result: false,
        other: serde_json::Map::new(),
    }
}

fn calm() -> Watched {
    Watched { awake: 0, minutes: 30, launching: false }
}

fn follows(stage: Stage, task: &Operation) -> Option<Update> {
    follow(&receipt(stage), Some(task), &calm(), T0 + 4000)
}

#[test]
fn a_task_that_waits_for_a_yes_is_waiting_for_you_and_neither_running_nor_failed() {
    let update = follows(Stage::Claimed, &operation()).unwrap();
    assert_eq!(update.stage, Stage::Waiting);
    assert_eq!(update.native, None);
}

#[test]
fn a_thread_that_is_working_is_running_and_its_name_is_kept() {
    let update = follows(Stage::Claimed, &running(operation())).unwrap();
    assert_eq!((update.stage, update.native.as_deref()), (Stage::Running, Some("thread-1")));
}

#[test]
fn a_question_is_waiting_for_your_answer_and_says_what_it_is() {
    let mut op = running(operation());
    op.phase = Phase::NeedsAnswer;
    op.asks.push(Asked { request: "q-1".into(), seq: 0, text: "Which branch is it?".into(), at: 1, until: None, state: AskState::Open, kind: Default::default() });
    let update = follows(Stage::Running, &op).unwrap();
    assert_eq!((update.stage, update.why.as_str()), (Stage::NeedsYou, "Which branch is it?"));
}

#[test]
fn a_thread_that_is_gone_is_interrupted_and_one_that_was_stopped_is_stopped() {
    let mut op = running(operation());
    op.phase = Phase::Interrupted;
    op.reason = Some(Reason::Gone);
    assert_eq!(follows(Stage::Running, &op).unwrap().stage, Stage::Interrupted);
    op.reason = Some(Reason::Stopped);
    assert_eq!(follows(Stage::Running, &op).unwrap().stage, Stage::Stopped);
}

#[test]
fn a_start_that_cannot_be_proven_is_unproven_and_nothing_here_starts_it_again() {
    let mut op = operation();
    op.phase = Phase::Uncertain;
    op.reason = Some(Reason::StartUnproven);
    let update = follows(Stage::Claimed, &op).unwrap();
    assert_eq!(update.stage, Stage::Unproven);
    assert!(update.why.contains("cannot be told"), "{}", update.why);
}

#[test]
fn how_a_task_ended_is_what_the_receipt_says_and_a_finished_thread_is_not_a_passed_check() {
    let mut done = ended(operation(), Outcome::Done);
    done.report = Some(report("The build failed on three tests."));
    let update = follows(Stage::Running, &done).unwrap();
    assert_eq!(update.stage, Stage::Finished, "the Thread ended and said what it did");
    assert_eq!(update.why, "The build failed on three tests.", "and what it said is kept as it said it");

    let mut blocked = ended(operation(), Outcome::Blocked);
    blocked.report = Some(Report { kind: Kind::Blocker, ..report("It needs the staging token.") });
    assert_eq!(follows(Stage::Running, &blocked).unwrap().stage, Stage::Blocked);

    assert_eq!(follows(Stage::Running, &ended(operation(), Outcome::Stopped)).unwrap().stage, Stage::Stopped);
    assert_eq!(follows(Stage::Running, &ended(operation(), Outcome::Withdrawn)).unwrap().stage, Stage::Stopped);
    assert_eq!(follows(Stage::Running, &ended(operation(), Outcome::Dropped)).unwrap().stage, Stage::Unproven);
}

#[test]
fn a_failure_is_told_by_what_it_said() {
    let mut withdrawn = ended(operation(), Outcome::Withdrawn);
    withdrawn.note = Some("The worker could not confirm the brief".into());
    let receipt = follows(Stage::Running, &withdrawn).unwrap();
    assert_eq!(receipt.stage, Stage::Stopped);
    assert_eq!(Some(receipt.why), withdrawn.note);
    let mut failed = ended(operation(), Outcome::Failed);
    failed.note = Some("the agent ended with code 1".into());
    assert_eq!(follows(Stage::Running, &failed).unwrap().stage, Stage::Failed);
    failed.note = Some("fetch failed".into());
    assert_eq!(follows(Stage::Running, &failed).unwrap().stage, Stage::Offline, "a network that was gone says nothing of whether the trigger works");
    failed.note = None;
    assert_eq!(follows(Stage::Running, &failed).unwrap().stage, Stage::Failed);
}

#[test]
fn a_run_is_timed_out_by_the_time_the_computer_was_awake_and_not_by_the_clock() {
    let op = running(operation());
    let line = receipt(Stage::Running);
    let at = |awake| follow(&line, Some(&op), &Watched { awake, minutes: 30, launching: false }, T0 + 10 * 3600).unwrap();
    assert_eq!(at(1800).stage, Stage::Running, "the clock says ten hours and the computer was awake for thirty minutes: it is still going");
    let timed = at(1801);
    assert_eq!(timed.stage, Stage::TimedOut);
    assert!(timed.why.contains("30 minutes"), "{}", timed.why);
}

#[test]
fn a_claim_that_no_start_answered_is_unproven_after_a_while_and_not_before() {
    let line = receipt(Stage::Claimed);
    let watched = |launching| Watched { awake: 0, minutes: 30, launching };
    assert_eq!(follow(&line, None, &watched(false), line.at + CLAIM_GRACE), None, "a start takes a moment");
    assert_eq!(follow(&line, None, &watched(true), line.at + CLAIM_GRACE + 600), None, "and a start that is on its way is not lost");
    let lost = follow(&line, None, &watched(false), line.at + CLAIM_GRACE + 1).unwrap();
    assert_eq!(lost.stage, Stage::Unproven);
    assert!(lost.why.contains("not started again"), "{}", lost.why);
}

#[test]
fn a_clock_correction_cannot_hide_a_late_task_or_override_a_live_launch() {
    let line = receipt(Stage::Claimed);
    let earlier = line.at - 86_400;
    let task = running(operation());
    let mut watched = Watched { awake: CLAIM_GRACE, minutes: 1, ..calm() };
    assert!(follow(&line, Some(&task), &watched, earlier).is_none());
    watched.awake += 1;
    watched.launching = true;
    assert!(follow(&line, None, &watched, earlier).is_none());
    watched.launching = false;
    let recovered = follow(&line, Some(&task), &watched, earlier).unwrap();
    assert_eq!(recovered.stage, Stage::Running);
    assert_eq!(recovered.task.as_ref(), Some(&task.id));
}

#[test]
fn a_claim_that_was_just_made_is_left_to_whoever_made_it_whatever_the_task_layer_shows() {
    let line = receipt(Stage::Claimed);
    let half_way = operation();
    assert_eq!(follow(&line, Some(&half_way), &calm(), line.at + 5), None, "a task that is written down and not yet said yes to is not an answer");
    assert_eq!(follow(&line, Some(&running(operation())), &Watched { launching: true, ..calm() }, line.at + 600), None, "nor is one that this program is starting now");
    assert_eq!(follow(&line, Some(&half_way), &calm(), line.at + CLAIM_GRACE + 1).map(|update| update.stage), Some(Stage::Waiting), "and once whoever made it is long gone, what the task layer says is");
}

#[test]
fn an_approved_wake_follows_its_own_result_without_waiting_out_the_start_timeout() {
    let mut line = receipt(Stage::Claimed);
    let mut op = ended(operation(), Outcome::Done);
    op.report = Some(report("87"));
    line.task = Some(task_id(12));
    let now = line.at + 5;
    assert_eq!(follow(&line, Some(&op), &calm(), now), None);
    line.task = Some(op.id.clone());
    assert_eq!(follow(&line, Some(&op), &Watched { launching: true, ..calm() }, now), None);
    let update = follow(&line, Some(&op), &calm(), now).unwrap();
    assert_eq!((update.stage, update.why.as_str()), (Stage::Finished, "87"));
    assert_eq!(update.task, line.task);
}

#[test]
fn a_task_that_the_task_layer_does_not_know_is_unproven() {
    let mut line = receipt(Stage::Running);
    line.task = Some(task_id(9));
    let update = follow(&line, None, &calm(), T0 + 4000).unwrap();
    assert_eq!(update.stage, Stage::Unproven);
}

#[test]
fn what_the_receipt_says_already_is_not_written_again() {
    let op = running(operation());
    let mut line = receipt(Stage::Running);
    line.task = Some(op.id.clone());
    line.native = Some("thread-1".into());
    assert_eq!(follow(&line, Some(&op), &calm(), T0 + 4000), None);
}

/// The first `count` runs of a trigger that is on, each claimed and then set to what `how` says.
fn runs(book: &mut Book, id: &TriggerId, count: u64, how: &[(Stage, &str)]) {
    for k in 0..count {
        let due = T0 + (k as i64 + 1) * 3600;
        let want = time_want(book, id, due);
        let Decision::Go(granted) = book.decide(&want, &Caps::default(), due).unwrap() else { panic!("the run {k} was not claimed") };
        let (stage, why) = how[k as usize];
        let update = Update { trigger: id.clone(), n: granted.n, stage, task: Some(task_id(u128::from(granted.n))), native: Some("thread".into()), why: why.to_string(), spent: None };
        assert!(book.apply(&update, due + 60).unwrap());
    }
}

fn state_of(book: &Book, id: &TriggerId) -> State {
    book.get(id).unwrap().state.clone()
}

#[test]
fn three_runs_that_failed_of_their_own_accord_pause_the_trigger_and_say_how_to_go_on() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    runs(&mut book, &id, 2, &[(Stage::Failed, "the agent ended with code 1"), (Stage::Failed, "the agent ended with code 1")]);
    assert!(matches!(state_of(&book, &id), State::Enabled { .. }), "two are not three");
    assert_eq!(book.failures_in_a_row(&id).0, 2);
    let due = T0 + 3 * 3600;
    let want = time_want(&book, &id, due);
    let Decision::Go(granted) = book.decide(&want, &Caps::default(), due).unwrap() else { panic!() };
    let update = Update { trigger: id.clone(), n: granted.n, stage: Stage::Failed, task: None, native: Some("thread".into()), why: "the agent ended with code 1".into(), spent: None };
    book.apply(&update, due + 60).unwrap();
    let State::Paused { why, note, .. } = state_of(&book, &id) else { panic!("{:?}", state_of(&book, &id)) };
    assert_eq!(why, Pause::Failures);
    assert!(note.contains("resume"), "it says what to do: {note}");
    assert!(note.contains("ended with code 1"), "and why: {note}");
    let next = time_want(&book, &id, due + 3600);
    assert!(matches!(book.decide(&next, &Caps::default(), due + 3600).unwrap(), Decision::Quiet(_)), "a paused trigger wakes nothing");
}

#[test]
fn a_run_that_went_well_ends_the_count() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let failed = (Stage::Failed, "the agent ended with code 1");
    runs(&mut book, &id, 5, &[failed, failed, (Stage::Finished, "done"), failed, failed]);
    assert!(matches!(state_of(&book, &id), State::Enabled { .. }));
    assert_eq!(book.failures_in_a_row(&id).0, 2);
}

#[test]
fn what_the_world_did_neither_counts_nor_ends_the_count() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let failed = (Stage::Failed, "the agent ended with code 1");
    runs(
        &mut book,
        &id,
        6,
        &[failed, (Stage::Offline, "fetch failed"), (Stage::Failed, "overloaded_error"), (Stage::Interrupted, "its Thread is gone"), (Stage::Stopped, "it was stopped"), failed],
    );
    assert_eq!(book.failures_in_a_row(&id).0, 2, "a network, a provider, a Thread that went away and a person who stopped it are not the trigger's failures");
    assert!(matches!(state_of(&book, &id), State::Enabled { .. }));
}

#[test]
fn a_timeout_counts_as_the_runs_own() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    runs(&mut book, &id, 3, &[(Stage::TimedOut, "still going after 30 minutes"); 3]);
    assert!(matches!(state_of(&book, &id), State::Paused { why: Pause::Failures, .. }));
}

#[test]
fn a_resume_starts_the_count_again_and_what_came_while_paused_is_left() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    runs(&mut book, &id, 3, &[(Stage::Failed, "the agent ended with code 1"); 3]);
    assert!(matches!(state_of(&book, &id), State::Paused { .. }));
    book.resume(&id, stand(), T0 + 20_000).unwrap();
    assert!(matches!(state_of(&book, &id), State::Enabled { .. }));
    assert_eq!(book.failures_in_a_row(&id).0, 0);
    assert_eq!(book.get(&id).unwrap().cursor.handled, Some(T0 + 20_000), "it is looked at from here");
}

#[test]
fn a_run_that_failed_is_told_once_as_a_result_and_a_pause_once_as_a_decision() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    runs(&mut book, &id, 3, &[(Stage::Failed, "the agent ended with code 1"); 3]);
    let told = book.take_notices(16);
    assert_eq!(told.len(), 4, "three failures and one pause: {told:?}");
    assert!(book.take_notices(16).is_empty(), "each is told once");
}

fn claimed(book: &mut Book, id: &TriggerId) -> u64 {
    let due = T0 + 3600;
    let want = time_want(book, id, due);
    match book.decide(&want, &Caps::default(), due).unwrap() {
        Decision::Go(granted) => granted.n,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_start_that_was_made_is_a_running_run_with_its_thread() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = claimed(&mut book, &id);
    let started = Launched::Started { task: task_id(1), native: "thread-1".into() };
    book.landed(&id, n, &started, T0 + 3601).unwrap();
    let line = book.receipt(&id, n).unwrap();
    assert_eq!((line.stage, line.native.as_deref(), line.task.clone()), (Stage::Running, Some("thread-1"), Some(task_id(1))));
    assert!(line.invoked());
    book.landed(&id, n, &Launched::Refused(Barred::Agent("x".into())), T0 + 3602).unwrap();
    assert_eq!(book.receipt(&id, n).unwrap().stage, Stage::Running, "what was written once is not written over by a second answer");
}

#[test]
fn a_run_that_waits_for_a_yes_asked_no_model() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = claimed(&mut book, &id);
    book.landed(&id, n, &Launched::Waiting { task: task_id(1), why: "no grant covers it".into() }, T0 + 3601).unwrap();
    let line = book.receipt(&id, n).unwrap();
    assert_eq!(line.stage, Stage::Waiting);
    assert!(!line.invoked(), "nothing was started");
}

#[test]
fn a_start_that_cannot_be_told_is_kept_as_it_is_and_counts_as_a_possible_model_call() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = claimed(&mut book, &id);
    book.landed(&id, n, &Launched::Unproven { task: Some(task_id(1)), why: "the connection dropped".into() }, T0 + 3601).unwrap();
    let line = book.receipt(&id, n).unwrap();
    assert_eq!(line.stage, Stage::Unproven);
    assert!(line.invoked(), "it may have asked");
    assert!(matches!(state_of(&book, &id), State::Enabled { .. }));
}

#[test]
fn a_start_that_was_refused_for_certain_gives_the_place_back() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = claimed(&mut book, &id);
    book.landed(&id, n, &Launched::Refused(Barred::Agent("the agent is signed out".into())), T0 + 3601).unwrap();
    let line = book.receipt(&id, n).unwrap();
    assert_eq!((line.stage, line.skip), (Stage::Skipped, Some(Skip::Agent)));
    assert!(!line.invoked());
    assert!(matches!(state_of(&book, &id), State::Enabled { .. }), "a signed-out agent is waited for, and the trigger stays on");
    assert!(!book.is_busy(&id));
}

#[test]
fn a_lost_allowance_or_a_changed_agent_pauses_the_trigger_and_never_goes_on_as_another() {
    for (barred, why) in [(Barred::Scope("the assistant may not work here".into()), Pause::Scope), (Barred::Changed("the account is not the same".into()), Pause::Changed)] {
        let mut book = bare();
        let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
        let n = claimed(&mut book, &id);
        book.landed(&id, n, &Launched::Refused(barred), T0 + 3601).unwrap();
        assert!(matches!(state_of(&book, &id), State::Paused { why: found, .. } if found == why), "{why:?}");
    }
}

#[test]
fn a_start_that_failed_at_the_door_counts_as_the_runs_own_unless_the_network_was_gone() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = claimed(&mut book, &id);
    book.landed(&id, n, &Launched::Refused(Barred::NotStarted("fetch failed".into())), T0 + 3601).unwrap();
    assert_eq!(book.receipt(&id, n).unwrap().stage, Stage::Offline);
    assert_eq!(book.failures_in_a_row(&id).0, 0);
    let due = T0 + 7200;
    let want = time_want(&book, &id, due);
    let Decision::Go(second) = book.decide(&want, &Caps::default(), due).unwrap() else { panic!() };
    book.landed(&id, second.n, &Launched::Refused(Barred::NotStarted("the agent ended with code 1".into())), due + 1).unwrap();
    assert_eq!(book.receipt(&id, second.n).unwrap().stage, Stage::Failed);
    assert_eq!(book.failures_in_a_row(&id).0, 1);
}

#[test]
fn an_event_that_could_not_be_made_a_run_is_one_line_and_is_used_up() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let want = time_want(&book, &id, T0 + 3600);
    let barred = Barred::Agent("the agent is signed out".into());
    book.barred(&id, want.cause.clone(), want.key.clone(), &want.advance, &barred, T0 + 3600).unwrap();
    book.barred(&id, want.cause.clone(), want.key.clone(), &want.advance, &barred, T0 + 3601).unwrap();
    assert_eq!(book.receipts().len(), 1, "the same moment twice is one line");
    assert_eq!(book.get(&id).unwrap().cursor.handled, Some(T0 + 3600));
    assert!(!book.is_busy(&id));
}

#[test]
fn moments_that_are_refused_for_the_same_reason_are_one_line_that_counts_them() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let signed_out = Barred::Agent("the agent is signed out".into());
    for k in 1..=4 {
        let want = time_want(&book, &id, T0 + 3600 * k);
        book.barred(&id, want.cause.clone(), want.key.clone(), &want.advance, &signed_out, T0 + 3600 * k).unwrap();
    }
    assert_eq!(book.receipts().len(), 1);
    let line = book.receipts().last().unwrap();
    assert_eq!((line.skip, line.repeats), (Some(Skip::Agent), 3), "the first moment is the line and three more came after it");
    assert_eq!(book.get(&id).unwrap().cursor.handled, Some(T0 + 4 * 3600), "and every one of them is used up");
    let spent = Barred::Budget("the budget of this project is used up".into());
    let want = time_want(&book, &id, T0 + 5 * 3600);
    book.barred(&id, want.cause.clone(), want.key.clone(), &want.advance, &spent, T0 + 5 * 3600).unwrap();
    assert_eq!(book.receipts().len(), 2, "another reason is another line");
}

#[test]
fn a_refusal_before_a_claim_that_says_the_allowance_is_gone_pauses_the_trigger() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "on github pr_opened", plenty());
    let cause = Cause::Github { event: "pr_opened".into(), number: 7 };
    book.barred(&id, cause, "github:pr_opened:#7".into(), &Advance::Nothing, &Barred::Scope("not allowed".into()), T0).unwrap();
    assert!(matches!(state_of(&book, &id), State::Paused { why: Pause::Scope, .. }));
    assert_eq!(book.receipts().len(), 1);
}

#[test]
fn what_a_run_cost_is_written_only_where_the_agent_said() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = claimed(&mut book, &id);
    assert!(!book.spent(&id, n, Spent::default()), "no figure is no figure, and none is invented");
    assert_eq!(book.receipt(&id, n).unwrap().spent, None);
    assert!(book.spent(&id, n, Spent { tokens: Some(1200), micro_usd: None }));
    assert_eq!(book.receipt(&id, n).unwrap().spent, Some(Spent { tokens: Some(1200), micro_usd: None }));
}

#[test]
fn a_trial_that_started_after_a_yes_still_shows_what_the_trigger_does() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let want = Want { cause: Cause::Trial, key: "hand:1".into(), advance: Advance::Nothing, ..time_want(&book, &id, 0) };
    let Decision::Go(granted) = book.decide(&want, &Caps::default(), T0).unwrap() else { panic!() };
    book.landed(&id, granted.n, &Launched::Waiting { task: task_id(1), why: "no grant".into() }, T0).unwrap();
    assert!(!book.get(&id).unwrap().trial_current());
    let update = Update { trigger: id.clone(), n: granted.n, stage: Stage::Running, task: Some(task_id(1)), native: Some("thread-1".into()), why: String::new(), spent: None };
    assert!(book.apply(&update, T0 + 60).unwrap());
    assert!(book.get(&id).unwrap().trial_current(), "the person said yes, the Thread ran, and the trial counts");
}

#[test]
fn a_trial_requires_a_thread_and_loses_credit_on_an_unsuccessful_end() {
    for stage in [Stage::Running, Stage::NeedsYou, Stage::Finished] {
        assert!(stage.shows_trial());
    }
    for stage in [
        Stage::Claimed, Stage::Waiting, Stage::Blocked, Stage::Failed, Stage::TimedOut, Stage::Stopped,
        Stage::Interrupted, Stage::Unproven, Stage::Offline, Stage::Skipped,
    ] {
        assert!(!stage.shows_trial(), "{stage:?}");
    }
}

#[test]
fn a_reassigned_schedule_cannot_consume_the_original_owners_result() {
    let mut book = bare();
    let owner = someone();
    let other = crate::assistants::id::AssistantId::fresh(|one| one == &owner).unwrap();
    let id = bare_trigger(&mut book, &owner, "every 1h", plenty());
    let n = claimed(&mut book, &id);
    book.landed(&id, n, &Launched::Waiting { task: task_id(3), why: String::new() }, T0 + 3601).unwrap();
    let at = book.slot(&id).unwrap();
    book.trigger_mut(at).assistant = other;
    assert!(book.take_notices(1).is_empty());
    let line = book.receipt(&id, n).unwrap();
    assert!(!line.told_decision && !line.told_result && !line.invoked());
    assert_eq!(line.task.as_ref(), Some(&task_id(3)));
    book.trigger_mut(at).assistant = owner.clone();
    assert!(book.take_notices(0).is_empty());
    let pending = book.take_notices(1);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].assistant, owner);
    assert!(book.take_notices(1).is_empty());
    assert_eq!(book.receipt(&id, n).unwrap().stage, Stage::Waiting);
}

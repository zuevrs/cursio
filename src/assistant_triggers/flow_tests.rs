//! The whole path, with stand-ins for the agents, the grants, the budget and the disk: a trigger is made, tried by hand, switched on and woken by a clock, by files or by GitHub, and every promise of the
//! module is asked of the same files a person's windows would share. "Asked" is the number of times an agent was asked to start a Thread, which is the number of times a model could have been woken.
//! Every call of `Rig::run` is one run of the program, so a second call is a restart.

use super::Fault;
use super::claim::Decision;
use super::door::Barred;
use super::driver::{Stepped, Woke};
use super::fixtures::{Grants, How, Reply, Rig, T0, time_want};
use super::limits::{Caps, Held};
use super::make::Make;
use super::notice::NoticeKind;
use super::record::{Cause, Pause, Quota, Skip, Spent, Stage, State, TriggerId, press_of};
use super::settle::CLAIM_GRACE;
use super::status::Said;
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::record::{Access, Caller, Origin};
use crate::gitops::{LookTrouble, PrEvent};
use crate::scheduler::github::Heard;

const HOUR: i64 = 3_600;

/// A trigger that was tried by hand and switched on at `T0`: one Thread was asked of the agent, for the trial, and ended well.
fn armed(rig: &Rig, when: &str) -> TriggerId {
    armed_with(rig, when, Quota::default())
}

/// The same, with limits that say how many runs it may make in a day.
fn armed_with(rig: &Rig, when: &str, quota: Quota) -> TriggerId {
    let id = rig.trigger_with(when, Access::Read, quota);
    rig.run(|process| rig.arm(process, &id, T0));
    id
}

/// Limits that do not get in the way of a test that goes through many runs in a day.
fn roomy() -> Quota {
    Quota { per_day: 12, at_once: 1, minutes: 30 }
}

fn stepped(rig: &Rig, now: i64) -> Stepped {
    rig.run(|process| process.driver.step(now))
}

/// The numbers of the runs that a step started.
fn started(step: &Stepped) -> Vec<u64> {
    step.woke.iter().filter_map(|(_, woke)| if let Woke::Started { n } = woke { Some(*n) } else { None }).collect()
}

fn shown(rig: &Rig, now: i64) -> super::status::Status {
    rig.run(|process| process.driver.statuses(now)).remove(0)
}

#[test]
fn a_new_trigger_is_off_and_nothing_wakes_a_model_however_long_it_waits() {
    let rig = Rig::new("flow-off");
    let time = rig.trigger("every 1h");
    let files = rig.trigger("on file_changed \"src/**/*.rs\" debounce 30s");
    let news = rig.trigger("on github pr_opened");
    let revision = rig.book().revision();
    for hours in [1, 5, 30, 200] {
        assert_eq!(stepped(&rig, T0 + hours * HOUR), Stepped::default(), "after {hours} hours");
    }
    let heard = Heard { folder: rig.world.root.to_string_lossy().into_owned(), event: PrEvent::Opened, outcome: Ok(vec![7]) };
    assert_eq!(rig.run(|process| process.driver.github(std::slice::from_ref(&heard), T0 + HOUR)), Stepped::default());
    assert_eq!((rig.agents.asked(), rig.grants.checks(), rig.sight.looks()), (0, 0, 0), "no agent, no grant and no disk was asked");
    assert!(rig.world.tasks.read().all().is_empty());
    assert_eq!(rig.book().revision(), revision, "and nothing was written");
    for id in [&time, &files, &news] {
        assert_eq!(rig.book().get(id).unwrap().state, State::Disabled);
    }
}

#[test]
fn a_trigger_is_never_switched_on_before_it_was_tried() {
    let rig = Rig::new("flow-untried");
    let id = rig.trigger("every 1h");
    assert_eq!(rig.run(|process| process.driver.enable(&id, T0)), Err(Fault::NotTrialled));
    assert_eq!(rig.book().get(&id).unwrap().state, State::Disabled);
}

#[test]
fn a_trial_shows_its_effect_as_a_thread_and_switching_on_is_a_separate_yes() {
    let rig = Rig::new("flow-trial");
    let id = rig.trigger("every 1h");
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Trial, T0).unwrap());
    assert_eq!(woke, Woke::Started { n: 1 });
    assert_eq!(rig.agents.asked(), 1);
    let line = rig.receipt(&id, 1);
    assert_eq!((line.cause.clone(), line.stage), (Cause::Trial, Stage::Running));
    let task = rig.task(&rig.task_of(&id, 1));
    assert_eq!(task.origin, Origin::Scheduled { automation: id.automation(), run: "1".into() }, "a run is a task of the task layer, traced back to its trigger");
    assert_eq!(task.owner, rig.world.owner);
    assert_eq!(rig.book().get(&id).unwrap().state, State::Disabled, "a trial does not switch the trigger on");
    assert_eq!(stepped(&rig, T0 + 2 * HOUR), Stepped::default(), "and a trigger that is off wakes nothing by the clock");
    rig.end(&task.id, How::Done("looked at the project"));
    rig.run(|process| {
        assert_eq!(process.driver.settle(T0 + 10), 1);
        process.driver.enable(&id, T0 + 20).unwrap();
    });
    assert_eq!(rig.receipt(&id, 1).stage, Stage::Finished);
    let on = rig.book().get(&id).unwrap().clone();
    assert!(matches!(on.state, State::Enabled { since } if since == T0 + 20));
    assert!(on.approved.is_some(), "what it was switched on for is kept");
    assert_eq!(rig.agents.asked(), 1, "switching on asked no model");
}

#[test]
fn a_trial_of_a_run_that_waits_for_a_yes_counts_once_the_person_has_said_it() {
    let rig = Rig::with_grants("flow-no-grant-trial", Grants::none());
    let id = rig.trigger("every 1h");
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Trial, T0).unwrap());
    assert!(matches!(woke, Woke::Waiting { n: 1, .. }), "{woke:?}");
    assert_eq!(rig.agents.asked(), 0, "no grant covers it, so nothing started");
    assert_eq!(rig.run(|process| process.driver.enable(&id, T0 + 1)), Err(Fault::NotTrialled), "nothing has been shown yet");
    let told = rig.run(|process| process.driver.notices(16));
    assert_eq!(told.iter().filter(|notice| notice.kind == NoticeKind::Decision).count(), 1, "{told:?}");
    rig.grants.allow();
    rig.run(|process| {
        let task = rig.task_of(&id, 1);
        process.dispatcher.approve(&task, &process.here).unwrap();
        process.dispatcher.dispatch(&task, &process.here).unwrap();
        process.driver.settle(T0 + 10);
        process.driver.enable(&id, T0 + 20).unwrap();
    });
    assert_eq!(rig.receipt(&id, 1).stage, Stage::Running);
    assert!(rig.book().get(&id).unwrap().is_enabled());
}

#[test]
fn a_due_moment_starts_one_thread_once_even_when_the_program_restarts() {
    let rig = Rig::new("flow-once");
    let id = armed(&rig, "every 1h");
    let before = rig.agents.asked();
    assert_eq!(stepped(&rig, T0 + HOUR).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    for later in [T0 + HOUR + 1, T0 + HOUR + 30, T0 + 2 * HOUR - 1] {
        assert!(stepped(&rig, later).woke.is_empty(), "{later}");
    }
    assert_eq!(rig.agents.asked(), before + 1);
    assert_eq!(rig.receipt(&id, 2).cause, Cause::Time { due: T0 + HOUR });
}

#[test]
fn programs_that_see_one_moment_together_start_one_thread() {
    let rig = Rig::new("flow-race");
    let id = armed(&rig, "every 1h");
    let before = rig.agents.asked();
    let due = T0 + HOUR;
    let woke: Vec<Woke> = std::thread::scope(|scope| {
        let programs: Vec<_> = (0..4).map(|_| scope.spawn(|| rig.run(|process| process.driver.step(due)))).collect();
        programs.into_iter().flat_map(|program| program.join().unwrap().woke).map(|(_, woke)| woke).collect()
    });
    assert_eq!(woke.iter().filter(|woke| matches!(woke, Woke::Started { .. })).count(), 1, "{woke:?}");
    assert!(woke.iter().all(|woke| matches!(woke, Woke::Started { .. } | Woke::Duplicate)), "{woke:?}");
    assert_eq!(rig.agents.asked(), before + 1);
    assert_eq!(rig.book().receipts_of(&id).filter(|line| line.cause == Cause::Time { due }).count(), 1);
}

#[test]
fn a_program_that_stopped_after_taking_a_place_never_starts_it_again_by_itself() {
    let rig = Rig::new("flow-crash");
    let id = armed(&rig, "every 1h");
    let due = T0 + HOUR;
    let before = rig.agents.asked();
    let taken = rig.world.triggers.change(|book| {
        let want = time_want(book, &id, due);
        book.decide(&want, &Caps::default(), due)
    });
    assert!(matches!(taken, Ok(Decision::Go(_))), "the place was taken, and the program stopped before it started anything");
    assert!(stepped(&rig, due + 10).woke.is_empty());
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Claimed, "a start that was only just made is left to whoever made it");
    assert!(stepped(&rig, due + CLAIM_GRACE + 10).woke.is_empty());
    let line = rig.receipt(&id, 2);
    assert_eq!(line.stage, Stage::Unproven);
    assert!(line.why.contains("not started again"), "{}", line.why);
    assert_eq!(rig.agents.asked(), before, "nothing was sent for it, then or later");
    assert_eq!(started(&stepped(&rig, T0 + 2 * HOUR)), vec![3], "the next moment is an event of its own");
}

#[test]
fn an_orphan_claim_after_rollback_eventually_releases_its_slot_without_a_retry() {
    let rig = Rig::new("claim-rollback");
    let id = armed(&rig, "every 1h");
    let due = T0 + HOUR;
    let taken = rig.world.triggers.change(|book| {
        let want = time_want(book, &id, due);
        book.decide(&want, &Caps::default(), due)
    }).unwrap();
    let Decision::Go(grant) = taken else { panic!("expected an open claim") };
    let before = rig.agents.asked();
    rig.run(|process| {
        let back = due - HOUR;
        for offset in (0..=CLAIM_GRACE).step_by(10) {
            assert!(process.driver.step(back + offset).woke.is_empty());
        }
        assert_eq!(rig.receipt(&id, grant.n).stage, Stage::Claimed);
        assert_eq!(process.driver.step(back + CLAIM_GRACE + 1).settled, 1);
        assert_eq!(rig.receipt(&id, grant.n).stage, Stage::Unproven);
    });
    assert!(stepped(&rig, due).woke.is_empty());
    assert_eq!(rig.agents.asked(), before);
    let next = stepped(&rig, due + HOUR);
    assert!(matches!(next.woke.as_slice(), [(who, Woke::Started { n })] if who == &id && *n > grant.n));
}

#[test]
fn a_moment_that_is_held_back_by_a_run_that_is_not_over_is_left_and_not_made_up_later() {
    let rig = Rig::new("flow-held");
    let id = armed(&rig, "every 1h");
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    let held = stepped(&rig, T0 + 2 * HOUR);
    assert_eq!(held.woke, vec![(id.clone(), Woke::Held(Held::AtOnce { most: 1 }))]);
    assert_eq!(rig.agents.asked(), 2);
    rig.end(&rig.task_of(&id, 2), How::Done("nothing to report"));
    let next = stepped(&rig, T0 + 3 * HOUR);
    assert_eq!(next.woke, vec![(id.clone(), Woke::Started { n: 4 })], "{next:?}");
    let left: Vec<_> = rig.book().receipts_of(&id).filter(|line| line.stage == Stage::Skipped).map(|line| (line.n, line.skip)).collect();
    assert_eq!(left, vec![(3, Some(Skip::Busy))], "one line, and no run for it afterwards");
}

#[test]
fn a_clock_that_goes_back_never_runs_a_moment_twice() {
    let rig = Rig::new("flow-back");
    let id = armed(&rig, "every 1h");
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    for now in [T0 + HOUR - 600, T0 + HOUR, T0 + HOUR + 10, T0 - 5 * HOUR] {
        let step = stepped(&rig, now);
        assert!(step.woke.is_empty(), "at {now}: {step:?}");
    }
    assert_eq!(started(&stepped(&rig, T0 + 2 * HOUR)), vec![3]);
    assert_eq!(rig.agents.asked(), 3, "the trial and two runs, for two moments");
}

#[test]
fn a_one_time_trigger_runs_once_and_stays_done_through_restarts_and_a_clock_put_back() {
    let rig = Rig::new("flow-one-shot");
    let id = armed(&rig, "at 2027-01-15 12:00");
    let due = T0 + HOUR;
    assert_eq!(started(&stepped(&rig, due)), vec![2]);
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Done { .. }));
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    for now in [due + 1, due + 10 * HOUR, T0, T0 - HOUR] {
        assert!(stepped(&rig, now).woke.is_empty(), "{now}");
    }
    assert_eq!(rig.agents.asked(), 2);
    assert_eq!(shown(&rig, due + 5).said, Said::Done);
}

#[test]
fn a_one_time_trigger_whose_moment_was_slept_through_is_not_run_late() {
    let rig = Rig::new("flow-one-shot-late");
    let id = armed(&rig, "at 2027-01-15 12:00");
    let step = stepped(&rig, T0 + 3 * HOUR);
    assert_eq!((step.missed, started(&step)), (1, Vec::<u64>::new()));
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Done { .. }));
    assert_eq!(rig.agents.asked(), 1, "only the trial");
    assert_eq!(rig.last(&id).skip, Some(Skip::Missed));
}

#[test]
fn a_computer_that_slept_for_a_day_makes_one_line_and_no_catch_up() {
    let rig = Rig::new("flow-idle");
    let id = armed(&rig, "every 1h");
    let late = T0 + 30 * HOUR + 1_800;
    let step = stepped(&rig, late);
    assert_eq!((step.missed, started(&step)), (1, Vec::<u64>::new()));
    assert_eq!(rig.agents.asked(), 1, "thirty hours of moments asked no model");
    let lines: Vec<_> = rig.book().receipts_of(&id).filter(|line| line.stage == Stage::Skipped).map(|line| line.skip).collect();
    assert_eq!(lines, vec![Some(Skip::Missed)]);
    let status = shown(&rig, late);
    assert_eq!((status.said, status.failures, status.state), (Said::Asleep, 0, "on"), "asleep is not a failure");
    assert!(status.missed.is_some(), "one offer of a check now");
    for again in [late + 10, late + 20] {
        assert!(stepped(&rig, again).woke.is_empty());
    }
    assert_eq!(rig.book().receipts_of(&id).count(), 2, "no line for each step");
    assert_eq!(started(&stepped(&rig, T0 + 31 * HOUR)), vec![3], "the next moment runs once");
    assert!(rig.book().get(&id).unwrap().cursor.missed.is_none(), "a run answers the offer");
}

#[test]
fn a_check_by_hand_is_allowed_while_a_trigger_is_off_and_counts_like_any_other_run() {
    let rig = Rig::new("flow-manual");
    let id = armed(&rig, "every 1h");
    rig.run(|process| process.driver.disable(&id, T0 + 10)).unwrap();
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Manual, T0 + 20).unwrap());
    assert_eq!(woke, Woke::Started { n: 2 });
    assert_eq!(rig.run(|process| process.driver.run_now(&id, Cause::Manual, T0 + 20).unwrap()), Woke::Duplicate);
    assert_eq!(rig.book().get(&id).unwrap().state, State::Disabled);
    assert_eq!(shown(&rig, T0 + 30).counts.today, 2, "the trial and the check count in the day");
    assert!(rig.run(|process| process.driver.run_now(&id, Cause::Files, T0 + 40)).is_err(), "only a person's own run is made this way");
}

#[test]
fn a_trigger_whose_assistant_lost_the_folder_pauses_and_nothing_runs_until_a_person_says_so() {
    let rig = Rig::new("flow-revoked");
    let id = armed(&rig, "every 1h");
    let before = rig.agents.asked();
    let owner = rig.world.owner.clone();
    let seen = rig.world.people.read().get(&owner).unwrap().revision;
    let project = rig.book().get(&id).unwrap().project.clone();
    rig.world.people.revoke_project(&owner, seen, &project).unwrap();
    let step = stepped(&rig, T0 + HOUR);
    assert!(matches!(step.woke.as_slice(), [(_, Woke::Refused { n: None, barred: Barred::Scope(_) })]), "{step:?}");
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::Scope, .. }));
    assert_eq!(rig.agents.asked(), before);
    let seen = rig.world.people.read().get(&owner).unwrap().revision;
    rig.world.people.allow_folder(&owner, seen, &rig.world.root).unwrap();
    assert!(stepped(&rig, T0 + 2 * HOUR).woke.is_empty(), "the folder is allowed again, and the trigger stays paused: nothing is given back by itself");
    assert_eq!(rig.agents.asked(), before);
    rig.run(|process| process.driver.resume(&id, T0 + 2 * HOUR + 10)).unwrap();
    assert_eq!(started(&stepped(&rig, T0 + 3 * HOUR + 10)), vec![3]);
}

#[test]
fn a_trigger_whose_account_changed_pauses_and_is_never_run_as_another() {
    let mut rig = Rig::new("flow-account");
    let id = armed(&rig, "every 1h");
    let before = rig.agents.asked();
    rig.account = "personal".into();
    let step = stepped(&rig, T0 + HOUR);
    assert!(matches!(step.woke.as_slice(), [(_, Woke::Refused { barred: Barred::Changed(_), .. })]), "{step:?}");
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::Changed, .. }));
    assert_eq!(rig.agents.asked(), before);
    rig.run(|process| process.driver.resume(&id, T0 + 2 * HOUR)).unwrap();
    assert_eq!(rig.book().get(&id).unwrap().approved.as_ref().unwrap().account, "personal", "a person's yes takes it as it is now");
}

#[test]
fn a_run_that_no_grant_covers_waits_for_a_yes_and_holds_what_comes_after_it() {
    let rig = Rig::new("flow-grant-gone");
    let id = armed(&rig, "every 1h");
    rig.grants.refuse("no grant lets this assistant hand work to another agent yet");
    let before = rig.agents.asked();
    let first = stepped(&rig, T0 + HOUR);
    assert!(matches!(first.woke.as_slice(), [(_, Woke::Waiting { n: 2, .. })]), "{first:?}");
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Waiting);
    for k in 2..=4 {
        assert_eq!(stepped(&rig, T0 + k * HOUR).woke, vec![(id.clone(), Woke::Held(Held::WaitsForYes))]);
    }
    assert_eq!(rig.agents.asked(), before, "nothing was started, and nothing piled up behind the yes");
    let lines: Vec<_> = rig.book().receipts_of(&id).filter(|line| line.stage == Stage::Skipped).map(|line| (line.skip, line.repeats)).collect();
    assert_eq!(lines, vec![(Some(Skip::Busy), 2)], "one line for the whole wait, and it counts the moments it covered");
    let status = shown(&rig, T0 + 4 * HOUR);
    assert_eq!(status.said, Said::WaitingForYou);
    let told = rig.run(|process| process.driver.notices(16));
    assert_eq!(told.iter().filter(|notice| notice.kind == NoticeKind::Decision).count(), 1, "the decision is told once: {told:?}");
}

/// A start that cannot be told: whether the request arrived or not, a model may have been woken, so nothing is sent again, by this program or after a restart.
fn a_start_that_cannot_be_told(tag: &str, reply: Reply) {
    let rig = Rig::new(tag);
    let id = armed(&rig, "every 1h");
    rig.agents.script([reply]);
    let before = rig.agents.asked();
    let step = stepped(&rig, T0 + HOUR);
    assert!(matches!(step.woke.as_slice(), [(_, Woke::Unproven { n: 2, .. })]), "{step:?}");
    assert_eq!(rig.agents.asked(), before + 1);
    let line = rig.receipt(&id, 2);
    assert_eq!(line.stage, Stage::Unproven);
    assert!(line.invoked(), "a model may have been asked, and it counts");
    for k in 2..=5 {
        assert_eq!(stepped(&rig, T0 + k * HOUR).woke, vec![(id.clone(), Woke::Held(Held::AtOnce { most: 1 }))], "at hour {k}");
    }
    assert_eq!(rig.agents.asked(), before + 1, "not once more, by this program or after a restart");
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Unproven);
    let told = rig.run(|process| process.driver.notices(16));
    let decisions: Vec<_> = told.iter().filter(|notice| notice.kind == NoticeKind::Decision).map(|notice| notice.n).collect();
    assert_eq!(decisions, vec![Some(2)], "{told:?}");
}

#[test]
fn a_start_whose_answer_was_lost_after_the_thread_was_made_is_never_sent_again() {
    a_start_that_cannot_be_told("flow-unproven-after", Reply::LostAfter("the connection dropped"));
}

#[test]
fn a_start_whose_request_may_never_have_arrived_is_never_sent_again_either() {
    a_start_that_cannot_be_told("flow-unproven-before", Reply::LostBefore("the connection dropped"));
}

#[test]
fn a_budget_that_is_spent_is_a_line_that_counts_its_moments_and_asks_no_model() {
    let rig = Rig::new("flow-budget");
    let id = armed(&rig, "every 1h");
    rig.budget.spend_all("the budget of this project is used up");
    let before = rig.agents.asked();
    let step = stepped(&rig, T0 + HOUR);
    assert!(matches!(step.woke.as_slice(), [(_, Woke::Refused { n: None, barred: Barred::Budget(_) })]), "{step:?}");
    for k in 2..=4 {
        assert!(matches!(stepped(&rig, T0 + k * HOUR).woke.as_slice(), [(_, Woke::Refused { barred: Barred::Budget(_), .. })]));
    }
    assert_eq!(rig.agents.asked(), before);
    let lines: Vec<_> = rig.book().receipts_of(&id).filter(|line| line.stage == Stage::Skipped).map(|line| (line.skip, line.repeats)).collect();
    assert_eq!(lines, vec![(Some(Skip::Budget), 3)], "one line, and three more moments came after it");
    assert!(rig.book().get(&id).unwrap().is_enabled(), "a spent budget holds the trigger back and does not pause it");
}

#[test]
fn a_thread_that_could_not_go_on_is_for_a_person_and_a_stopped_one_is_no_failure() {
    let rig = Rig::new("flow-blocked");
    let id = armed_with(&rig, "every 1h", roomy());
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    rig.end(&rig.task_of(&id, 2), How::Blocked("The token for the registry has expired."));
    stepped(&rig, T0 + HOUR + 10);
    let line = rig.receipt(&id, 2);
    assert_eq!((line.stage, line.why.as_str()), (Stage::Blocked, "The token for the registry has expired."));
    assert_eq!(shown(&rig, T0 + HOUR + 20).said, Said::WaitingForYou);
    let told = rig.run(|process| process.driver.notices(16));
    assert_eq!(told.iter().filter(|notice| notice.kind == NoticeKind::Decision).count(), 1, "{told:?}");
    for k in 2..=5 {
        let n = k as u64 + 1;
        assert_eq!(started(&stepped(&rig, T0 + k * HOUR)), vec![n], "what is blocked does not hold the next moment, and a stop is not counted");
        rig.end(&rig.task_of(&id, n), How::Stopped);
        stepped(&rig, T0 + k * HOUR + 10);
        assert_eq!(rig.receipt(&id, n).stage, Stage::Stopped);
    }
    let status = shown(&rig, T0 + 6 * HOUR);
    assert_eq!((status.said, status.failures), (Said::Stopped, 0));
    assert!(rig.book().get(&id).unwrap().is_enabled());
}

#[test]
fn three_runs_that_failed_of_their_own_accord_pause_the_trigger_and_a_person_resumes_it() {
    let rig = Rig::new("flow-guard");
    let id = armed_with(&rig, "every 1h", roomy());
    rig.run(|process| {
        for k in 1..=3 {
            let due = T0 + k * HOUR;
            let n = k as u64 + 1;
            let step = process.driver.step(due);
            assert_eq!(step.woke, vec![(id.clone(), Woke::Started { n })], "{step:?}");
            rig.end(&rig.task_of(&id, n), How::Failed("the agent ended with code 1"));
            process.driver.settle(due + 1);
        }
    });
    let State::Paused { why, note, .. } = rig.book().get(&id).unwrap().state.clone() else { panic!("{:?}", rig.book().get(&id).unwrap().state) };
    assert_eq!(why, Pause::Failures);
    assert!(note.contains("resume") && note.contains("ended with code 1"), "{note}");
    let status = shown(&rig, T0 + 3 * HOUR + 2);
    assert_eq!((status.said, status.failures, status.guard_after), (Said::Paused(Pause::Failures), 3, 3));
    assert!(stepped(&rig, T0 + 4 * HOUR).woke.is_empty(), "a paused trigger wakes nothing");
    let told = rig.run(|process| process.driver.notices(16));
    assert_eq!(told.iter().filter(|notice| notice.kind == NoticeKind::Result).count(), 4, "the trial and the three failures: {told:?}");
    assert_eq!(told.iter().filter(|notice| notice.kind == NoticeKind::Decision).count(), 1, "and the pause, once");
    assert!(rig.run(|process| process.driver.notices(16)).is_empty());
    rig.run(|process| process.driver.resume(&id, T0 + 5 * HOUR)).unwrap();
    assert_eq!(started(&stepped(&rig, T0 + 6 * HOUR)), vec![5]);
}

#[test]
fn a_start_that_the_agent_refused_for_certain_is_a_failure_of_the_run() {
    let rig = Rig::new("flow-refused");
    let id = armed(&rig, "every 1h");
    rig.agents.script([Reply::Nothing("the agent said no"); 3]);
    for k in 1..=3 {
        let step = stepped(&rig, T0 + k * HOUR);
        assert!(matches!(step.woke.as_slice(), [(_, Woke::Refused { n: Some(_), barred: Barred::NotStarted(_) })]), "{step:?}");
    }
    assert_eq!(rig.receipt(&id, 4).stage, Stage::Failed);
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::Failures, .. }));
}

#[test]
fn a_run_that_was_refused_for_certain_leaves_no_task_for_a_later_yes() {
    let rig = Rig::new("flow-withdrawn");
    let id = armed(&rig, "every 1h");
    rig.agents.script([Reply::Nothing("the agent said no")]);
    let step = stepped(&rig, T0 + HOUR);
    assert!(matches!(step.woke.as_slice(), [(_, Woke::Refused { n: Some(2), barred: Barred::NotStarted(_) })]), "{step:?}");
    let tasks = rig.world.tasks.read();
    let one = tasks.by_press(&press_of(&id, 2)).expect("the run was written down as a task before the agent refused it");
    assert_eq!((one.phase, one.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "taken back, so that nobody can say yes to it later");
    assert!(one.packet.text.is_none(), "and its brief is let go of");
}

#[test]
fn a_thread_that_finished_and_reported_a_failed_build_is_finished_and_not_failed() {
    let rig = Rig::new("flow-finished");
    let id = armed(&rig, "every 1h");
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    rig.end(&rig.task_of(&id, 2), How::Done("The build failed on three tests; nothing was changed."));
    let status = {
        stepped(&rig, T0 + HOUR + 10);
        shown(&rig, T0 + HOUR + 10)
    };
    let line = rig.receipt(&id, 2);
    assert_eq!(line.stage, Stage::Finished, "the Thread ended: whether the build is well is for the person to read");
    assert_eq!(line.why, "The build failed on three tests; nothing was changed.");
    assert_eq!((status.said, status.failures), (Said::Finished, 0));
}

#[test]
fn a_run_that_goes_on_is_timed_out_by_the_time_the_computer_was_awake_and_not_by_a_sleep() {
    let rig = Rig::new("flow-timeout");
    let id = armed(&rig, "every 1h");
    rig.run(|process| {
        let start = T0 + HOUR;
        assert_eq!(started(&process.driver.step(start)), vec![2]);
        let wake = start + 5 * HOUR + 7;
        process.driver.step(wake);
        assert_eq!(rig.receipt(&id, 2).stage, Stage::Running, "five hours of sleep are not time that the run was going");
        for k in 1..=60 {
            process.driver.step(wake + 30 * k);
        }
        assert_eq!(rig.receipt(&id, 2).stage, Stage::Running, "thirty minutes awake is the most it may take");
        process.driver.step(wake + 30 * 61);
    });
    let line = rig.receipt(&id, 2);
    assert_eq!(line.stage, Stage::TimedOut);
    assert!(line.why.contains("30 minutes"), "{}", line.why);
    let status = shown(&rig, T0 + 7 * HOUR);
    assert_eq!(status.said, Said::TimedOut);
}

#[test]
fn a_person_is_told_what_needs_them_and_what_ended_once_and_nothing_else() {
    let rig = Rig::new("flow-notices");
    let id = armed(&rig, "every 1h");
    let told = rig.run(|process| process.driver.notices(16));
    assert_eq!(told.len(), 1, "the trial ended: {told:?}");
    assert_eq!(told[0].kind, NoticeKind::Result);
    assert!(rig.run(|process| process.driver.notices(16)).is_empty());
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    let task = rig.task_of(&id, 2);
    rig.ask(&task, "Which branch should I look at?");
    stepped(&rig, T0 + HOUR + 10);
    let told = rig.run(|process| process.driver.notices(16));
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].kind, NoticeKind::Decision);
    assert!(told[0].words.contains("Which branch"), "{}", told[0].words);
    for later in [T0 + HOUR + 20, T0 + 2 * HOUR, T0 + 3 * HOUR] {
        stepped(&rig, later);
        assert!(rig.run(|process| process.driver.notices(16)).is_empty(), "events held back behind the question say nothing: {later}");
    }
    rig.end(&task, How::Done("Looked at main."));
    stepped(&rig, T0 + 3 * HOUR + 10);
    let told = rig.run(|process| process.driver.notices(16));
    assert_eq!((told.len(), told[0].kind), (1, NoticeKind::Result), "{told:?}");
    assert_eq!(rig.task(&task).delivery, crate::assistant_tasks::record::Delivery::Owed, "the Thread that made the trigger is told by the task layer, once, and not by this");
}

#[test]
fn what_a_run_cost_is_kept_where_the_agent_said_it_and_never_made_up() {
    let rig = Rig::new("flow-cost");
    let id = armed(&rig, "every 1h");
    let said = Spent { tokens: Some(1_200), micro_usd: Some(30) };
    rig.costs.say(Some(said));
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    stepped(&rig, T0 + HOUR + 10);
    assert_eq!(rig.receipt(&id, 2).spent, Some(said));
    rig.costs.say(None);
    assert_eq!(started(&stepped(&rig, T0 + 2 * HOUR)), vec![3]);
    rig.end(&rig.task_of(&id, 3), How::Done("fine"));
    stepped(&rig, T0 + 2 * HOUR + 10);
    assert_eq!(rig.receipt(&id, 3).spent, None);
    let cost = shown(&rig, T0 + 3 * HOUR).cost;
    assert_eq!((cost.reported, cost.unreported, cost.tokens, cost.micro_usd), (1, 2, Some(1_200), Some(30)), "the trial and the last run did not say what they cost");
}

#[test]
fn the_helpers_of_an_assistant_hold_its_background_runs_and_a_held_moment_is_not_made_up() {
    let rig = Rig::new("flow-helpers");
    let id = armed(&rig, "every 1h");
    let helpers: Vec<_> = rig.run(|process| (1..=3).map(|k| rig.helper(process, &format!("helper-{k}"))).collect());
    let before = rig.agents.asked();
    let step = stepped(&rig, T0 + HOUR);
    assert_eq!(step.woke, vec![(id.clone(), Woke::Held(Held::AssistantAtOnce { most: 3 }))]);
    assert_eq!(rig.agents.asked(), before, "three helpers are going, whoever asked for them");
    rig.end(&helpers[0], How::Done("fine"));
    assert_eq!(started(&stepped(&rig, T0 + 2 * HOUR)), vec![3], "a place is free for the next moment, and the held one is not run late");
    assert_eq!(rig.agents.asked(), before + 1);
}

#[test]
fn the_same_pull_request_heard_twice_wakes_one_thread_and_news_of_three_is_one_run() {
    let rig = Rig::new("flow-github");
    let id = armed(&rig, "on github pr_opened");
    let before = rig.agents.asked();
    let folder = rig.world.root.to_string_lossy().into_owned();
    let heard = |event, numbers: Vec<u64>| Heard { folder: folder.clone(), event, outcome: Ok(numbers) };
    let seven = heard(PrEvent::Opened, vec![7]);
    let first = rig.run(|process| process.driver.github(std::slice::from_ref(&seven), T0 + 60));
    assert_eq!(first.woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    let again = rig.run(|process| process.driver.github(std::slice::from_ref(&seven), T0 + 120));
    assert_eq!(again.woke, vec![(id.clone(), Woke::Duplicate)]);
    assert_eq!((rig.agents.asked(), rig.receipt(&id, 2).repeats), (before + 1, 1));
    let elsewhere = [heard(PrEvent::ReviewRequested, vec![8]), Heard { folder: "/somewhere/else".into(), event: PrEvent::Opened, outcome: Ok(vec![9]) }];
    assert!(rig.run(|process| process.driver.github(&elsewhere, T0 + 180)).woke.is_empty(), "another kind of news and another project's are not this trigger's");
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    let three = heard(PrEvent::Opened, vec![10, 11, 12]);
    let batch = rig.run(|process| {
        process.driver.settle(T0 + 200);
        process.driver.github(std::slice::from_ref(&three), T0 + 300)
    });
    assert_eq!(batch.woke, vec![(id.clone(), Woke::Started { n: 3 })]);
    assert!(rig.receipt(&id, 3).why.contains("#11, #12"), "{}", rig.receipt(&id, 3).why);
    assert_eq!(rig.agents.asked(), before + 2, "three pull requests, one run");
    rig.end(&rig.task_of(&id, 3), How::Done("fine"));
    let replay = heard(PrEvent::Opened, vec![12, 10, 11]);
    let repeated = rig.run(|process| {
        process.driver.settle(T0 + 350);
        process.driver.github(&[replay], T0 + 360)
    });
    assert_eq!(repeated.woke, vec![(id.clone(), Woke::Duplicate)]);
    assert_eq!(rig.agents.asked(), before + 2);

    let overlap = heard(PrEvent::Opened, vec![10, 13, 13]);
    let mixed = rig.run(|process| process.driver.github(&[overlap], T0 + 420));
    assert_eq!(mixed.woke, vec![(id.clone(), Woke::Started { n: 4 })]);
    assert!(matches!(rig.receipt(&id, 4).cause, Cause::Github { number: 13, .. }));
    assert_eq!(rig.agents.asked(), before + 3);
}

#[test]
fn a_look_at_github_that_could_not_be_made_is_one_line_and_asks_no_model() {
    let rig = Rig::new("flow-github-trouble");
    let id = armed(&rig, "on github pr_opened");
    let before = rig.agents.asked();
    let trouble = Heard { folder: rig.world.root.to_string_lossy().into_owned(), event: PrEvent::Opened, outcome: Err(LookTrouble { kind: "gh_signed_out", words: "gh is not signed in".into() }) };
    for at in [T0 + 60, T0 + 120, T0 + 180] {
        let step = rig.run(|process| process.driver.github(std::slice::from_ref(&trouble), at));
        assert!(step.woke.is_empty());
    }
    let lines: Vec<_> = rig.book().receipts_of(&id).filter(|line| line.stage == Stage::Skipped).map(|line| line.skip).collect();
    assert_eq!(lines, vec![Some(Skip::Trouble)]);
    assert_eq!(rig.agents.asked(), before);
    assert!(rig.book().get(&id).unwrap().is_enabled(), "a person who is signed out of GitHub has not broken the trigger");
}

#[test]
fn a_thread_that_a_run_started_makes_no_triggers() {
    let rig = Rig::new("flow-recursion");
    let id = armed(&rig, "every 1h");
    assert_eq!(started(&stepped(&rig, T0 + HOUR)), vec![2]);
    let task = rig.task(&rig.task_of(&id, 2));
    let native = task.child.clone().unwrap().native;
    let ask = Make {
        assistant: rig.world.owner.clone(),
        folder: rig.world.root.clone(),
        name: "More".into(),
        when: "every 1h".into(),
        tz: Some("+03:00".into()),
        brief: "Do more.".into(),
        access: Access::Read,
        source: Caller { host: task.host.clone(), agent: task.executor.agent.clone(), thread: native, binding: None },
        quota: Quota::default(),
    };
    assert_eq!(rig.world.triggers.make(&rig.world.people, &rig.world.tasks, ask, T0 + HOUR), Err(Fault::Recursion));
    assert_eq!(rig.book().all().len(), 1);
}

#[test]
fn an_approved_trial_that_later_fails_cannot_keep_waking_by_itself() {
    let rig = Rig::with_grants("trial-failed-after-yes", Grants::none());
    let id = rig.trigger("every 1h");
    rig.run(|process| {
        process.driver.run_now(&id, Cause::Trial, T0).unwrap();
        rig.grants.allow();
        let task = rig.task_of(&id, 1);
        process.dispatcher.approve(&task, &process.here).unwrap();
        process.dispatcher.dispatch(&task, &process.here).unwrap();
        process.driver.settle(T0 + 1);
        process.driver.enable(&id, T0 + 2).unwrap();
        rig.end(&task, How::Failed("failed after approval"));
        process.driver.settle(T0 + 3);
    });
    let book = rig.book();
    let one = book.get(&id).unwrap();
    assert_eq!(one.state, State::Disabled);
    assert!(!one.trial_current());
    assert!(started(&stepped(&rig, T0 + 2 * HOUR)).is_empty());
    assert_eq!(rig.agents.asked(), 1);
}

#[test]
fn consent_and_a_matching_grant_survive_restart_without_replaying_the_trial() {
    let rig = Rig::with_grants("clock-consent-restart", Grants::none());
    let id = rig.trigger("every 1h");
    let trial = rig.run(|process| process.driver.run_now(&id, Cause::Trial, T0).unwrap());
    assert!(matches!(trial, Woke::Waiting { n: 1, .. }));
    assert!(stepped(&rig, T0 + 1).woke.is_empty());
    assert_eq!(rig.agents.asked(), 0);
    let task = rig.task_of(&id, 1);
    rig.grants.allow();
    rig.run(|process| {
        process.dispatcher.approve(&task, &process.here).unwrap();
        process.dispatcher.dispatch(&task, &process.here).unwrap();
    });
    rig.end(&task, How::Done("checked"));
    rig.run(|process| {
        process.driver.settle(T0 + 10);
        process.driver.enable(&id, T0 + 20).unwrap();
    });
    let due = T0 + HOUR + 20;
    assert_eq!(stepped(&rig, due).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    rig.end(&rig.task_of(&id, 2), How::Done("checked again"));
    assert!(stepped(&rig, due).woke.is_empty());
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Finished);
    assert_eq!(stepped(&rig, due + HOUR).woke, vec![(id, Woke::Started { n: 3 })]);
    assert!(stepped(&rig, due + HOUR + 1).woke.is_empty());
    assert_eq!(rig.agents.asked(), 3);
}

#[test]
fn concurrent_late_steps_record_one_miss_and_leave_the_next_due_time_available() {
    let rig = Rig::new("flow-late-race");
    let id = armed(&rig, "every 1h");
    let late = T0 + 30 * HOUR + 1800;
    let missed: u32 = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4).map(|_| scope.spawn(|| stepped(&rig, late))).collect();
        workers.into_iter().map(|worker| worker.join().unwrap().missed).sum()
    });
    assert_eq!(missed, 1);
    assert_eq!(rig.receipt(&id, 2).skip, Some(Skip::Missed));
    assert_eq!(rig.book().get(&id).unwrap().cursor.missed.as_ref().unwrap().count, 30);
    assert!(stepped(&rig, T0 + HOUR).woke.is_empty());
    assert_eq!(started(&stepped(&rig, T0 + 31 * HOUR)), vec![3]);
    assert_eq!(rig.agents.asked(), 2);
}

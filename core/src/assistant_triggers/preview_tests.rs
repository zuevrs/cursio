//! What a person is shown before a trigger is tried or switched on, and while it stays on. It is made of what is in hand now, so these tests change what is in hand (an account, a grant, a folder, a clock,
//! a day's runs) and read it again; and they check that reading it costs nothing: no agent is asked, no grant is checked, no disk is looked at and nothing is written.

use super::door::Barred;
use super::driver::Woke;
use super::fixtures::{ACCOUNT, Grants, How, Rig, T0};
use super::limits::{Held, Used};
use super::preview::{ByItself, Charge, Check, First, NEXT_SHOWN, Preview, Stop, Waits, Who};
use super::record::{Cause, Pause, Quota, TriggerId};
use super::watch::LOOK_EVERY;
use crate::assistant_tasks::record::Access;
use crate::gitops::PrEvent;

const HOUR: i64 = 3_600;

fn shown(rig: &Rig, id: &TriggerId, now: i64) -> Preview {
    rig.run(|process| process.driver.preview(id, now)).unwrap()
}

/// The next moments of a time that is waited for.
fn next_of(preview: &Preview) -> Vec<i64> {
    let Waits::Times { next, .. } = &preview.waits else { panic!("{:?}", preview.waits) };
    next.clone()
}

#[test]
fn a_new_trigger_is_shown_whole_and_a_trial_by_hand_comes_before_anything_runs_by_itself() {
    let rig = Rig::new("preview-new");
    let id = rig.trigger("daily 09:00");
    let one = rig.book().get(&id).unwrap().clone();
    let seen = shown(&rig, &id, T0);
    let Who::Ready(stand) = &seen.who else { panic!("{:?}", seen.who) };
    assert_eq!((stand.agent.as_str(), stand.model.as_deref(), stand.account.as_str(), stand.host.as_str()), ("codex", Some("gpt-test"), ACCOUNT, ""));
    assert_eq!((stand.project.clone(), stand.folder.as_str()), (one.project.clone(), one.folder.as_str()));
    assert_eq!((seen.name.as_str(), seen.folder.as_str(), seen.access, seen.differs), ("Watch the build", one.folder.as_str(), Access::Read, None));
    assert_eq!(seen.made_in, one.source, "the Thread that every result is owed to");
    assert_eq!(seen.first, First::Trial);
    assert_eq!(seen.charge, Charge { by_hand: Ok(()), by_itself: ByItself::Never("switched off") });
    let Waits::Times { zone, own, next } = &seen.waits else { panic!("{:?}", seen.waits) };
    assert_eq!((zone.name(), *own), ("+03:00", true));
    assert_eq!(next, &vec![T0 + 22 * HOUR, T0 + 46 * HOUR, T0 + 70 * HOUR], "09:00 on the next three days, in the zone that the trigger names");
    assert_eq!(next.len(), NEXT_SHOWN);
    assert!(seen.waits.words().contains("2027-01-16 09:00 +03:00"), "{}", seen.waits.words());
    assert_eq!(seen.checks, vec![Check::Clock, Check::Same, Check::LastRun, Check::Limits]);
    assert_eq!(seen.usage.trigger, Used { today: 0, per_day: 4, going: 0, at_once: 1 });
    assert_eq!(seen.usage.assistant, Used { today: 0, per_day: 48, going: 0, at_once: 3 });
    assert_eq!(seen.usage.person, Used { today: 0, per_day: 96, going: 0, at_once: 6 });
}

#[test]
fn reading_it_asks_no_agent_no_grant_and_no_disk_and_writes_nothing() {
    let rig = Rig::new("preview-free");
    let time = rig.trigger("every 1h");
    let files = rig.trigger("on file_changed \"src/**/*.rs\" debounce 30s");
    let news = rig.trigger("on github pr_opened");
    let revision = rig.book().revision();
    for id in [&time, &files, &news] {
        for now in [T0, T0 + HOUR, T0 + 30 * HOUR] {
            shown(&rig, id, now);
        }
    }
    assert_eq!((rig.agents.asked(), rig.grants.checks(), rig.sight.looks()), (0, 0, 0), "no agent, no grant and no disk was asked");
    assert_eq!(rig.book().revision(), revision, "and nothing was written");
    assert!(rig.world.tasks.read().all().is_empty());
}

#[test]
fn what_it_waits_for_decides_what_is_looked_at_before_a_model_is_asked() {
    let rig = Rig::new("preview-waits");
    let files = rig.trigger("on file_changed \"src/**/*.rs\" debounce 30s");
    let seen = shown(&rig, &files, T0);
    assert_eq!(seen.waits, Waits::Files { glob: "src/**/*.rs".into(), every: LOOK_EVERY, debounce: 30 });
    assert_eq!(seen.checks, vec![Check::Content, Check::Same, Check::LastRun, Check::Limits]);
    assert!(seen.waits.words().contains("src/**/*.rs") && seen.waits.words().contains("30 s"), "{}", seen.waits.words());
    let news = rig.trigger("on github review_requested");
    let seen = shown(&rig, &news, T0);
    assert_eq!(seen.waits, Waits::News { event: PrEvent::ReviewRequested });
    assert_eq!(seen.checks, vec![Check::News, Check::Same, Check::LastRun, Check::Limits]);
    for check in [Check::Clock, Check::Content, Check::News, Check::Same, Check::LastRun, Check::Limits] {
        assert!(!check.words().is_empty());
    }
}

#[test]
fn the_next_moments_are_told_in_the_zone_of_the_trigger_and_a_moment_that_has_gone_by_is_due_now() {
    let rig = Rig::new("preview-times");
    let twice = rig.trigger("daily 09:00,17:30");
    assert_eq!(next_of(&shown(&rig, &twice, T0)), vec![T0 + 6 * HOUR + 1_800, T0 + 22 * HOUR, T0 + 30 * HOUR + 1_800], "it is 11:00: the next is 17:30 and then 09:00");
    let every = rig.trigger("every 1h");
    rig.run(|process| rig.arm(process, &every, T0));
    let later = T0 + 5 * HOUR;
    let next = next_of(&shown(&rig, &every, later));
    assert_eq!((next[0], next.len()), (T0 + HOUR, NEXT_SHOWN), "a moment that has gone by and was not handled yet is told first: it is due now");
    assert!(next[1..].iter().all(|at| *at > later), "{next:?}");
    let partial = next_of(&shown(&rig, &every, later + 173));
    assert_eq!(partial[1], later + HOUR);
    let once = rig.trigger("at 2027-01-15 12:00");
    assert_eq!(next_of(&shown(&rig, &once, T0)), vec![T0 + HOUR]);
    let gone = shown(&rig, &once, T0 + 3 * HOUR);
    assert_eq!((next_of(&gone), gone.waits.words()), (Vec::<i64>::new(), "no moment is left".to_string()), "one moment, and none after it");
}

#[test]
fn what_comes_first_follows_the_trial_then_switching_on_then_a_pause_that_a_person_made() {
    let rig = Rig::new("preview-first");
    let id = rig.trigger("every 1h");
    assert_eq!(shown(&rig, &id, T0).first, First::Trial);
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Trial, T0).unwrap());
    assert_eq!(woke, Woke::Started { n: 1 });
    let tried = shown(&rig, &id, T0 + 1);
    assert_eq!((tried.first, tried.charge.by_itself), (First::SwitchOn, ByItself::Never("switched off")), "it was tried as it is, and nothing runs by itself until it is switched on");
    assert_eq!(tried.charge.by_hand, Err(Stop::Held(Held::AtOnce { most: 1 })), "the trial is not over");
    rig.end(&rig.task_of(&id, 1), How::Done("looked at the project"));
    rig.run(|process| process.driver.settle(T0 + 5));
    assert_eq!(shown(&rig, &id, T0 + 6).charge.by_hand, Ok(()));
    rig.run(|process| process.driver.enable(&id, T0 + 10)).unwrap();
    let on = shown(&rig, &id, T0 + 20);
    assert_eq!((on.first, on.charge.by_itself), (First::Running, ByItself::AfterChecks));
    rig.run(|process| process.driver.pause(&id, T0 + 30)).unwrap();
    let paused = shown(&rig, &id, T0 + 40);
    assert_eq!((paused.first, paused.charge.by_itself), (First::Paused(Pause::Manual), ByItself::Never("paused")));
    assert_eq!(paused.charge.by_hand, Ok(()), "a check by hand is still allowed while it is paused");
    rig.run(|process| process.driver.resume(&id, T0 + 50)).unwrap();
    assert_eq!(shown(&rig, &id, T0 + 60).first, First::Running);
}

#[test]
fn the_limits_count_runs_as_the_check_counts_them_and_a_day_that_moves_on_gives_the_runs_back() {
    let rig = Rig::new("preview-limits");
    let id = rig.trigger_with("every 1h", Access::Read, Quota { per_day: 2, at_once: 1, minutes: 30 });
    let other = rig.trigger("every 2h");
    rig.run(|process| {
        rig.arm(process, &id, T0);
        rig.arm(process, &other, T0 + 1);
    });
    let seen = shown(&rig, &id, T0 + 10);
    assert_eq!(seen.usage.trigger, Used { today: 1, per_day: 2, going: 0, at_once: 1 }, "the trial counts in the day like any other run");
    assert_eq!((seen.usage.assistant.today, seen.usage.person.today), (2, 2), "and so does the other trigger of the same assistant");
    assert_eq!(seen.charge.by_hand, Ok(()));
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Manual, T0 + 20).unwrap());
    assert_eq!(woke, Woke::Started { n: 2 });
    let going = shown(&rig, &id, T0 + 30);
    assert_eq!((going.usage.trigger.today, going.usage.trigger.going), (2, 1));
    assert_eq!(going.charge.by_hand, Err(Stop::Held(Held::AtOnce { most: 1 })));
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    rig.run(|process| process.driver.settle(T0 + 40));
    let used = shown(&rig, &id, T0 + 50);
    assert_eq!(used.usage.trigger, Used { today: 2, per_day: 2, going: 0, at_once: 1 });
    assert_eq!(used.charge.by_hand, Err(Stop::Held(Held::TriggerDay { most: 2 })));
    assert!(used.charge.by_hand.as_ref().unwrap_err().words().contains("2 runs"), "{}", used.charge.by_hand.as_ref().unwrap_err().words());
    let next_day = shown(&rig, &id, T0 + 25 * HOUR);
    assert_eq!((next_day.usage.trigger.today, next_day.charge.by_hand), (0, Ok(())), "the window moves back from now, and a run that is older than a day is not counted");
}

#[test]
fn a_run_that_waits_for_a_yes_holds_a_second_run_by_hand_and_says_so() {
    let rig = Rig::with_grants("preview-yes", Grants::none());
    let id = rig.trigger("every 1h");
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Trial, T0).unwrap());
    assert!(matches!(woke, Woke::Waiting { n: 1, .. }), "{woke:?}");
    let seen = shown(&rig, &id, T0 + 10);
    assert_eq!(seen.charge.by_hand, Err(Stop::Held(Held::WaitsForYes)));
    assert!(seen.charge.by_hand.as_ref().unwrap_err().words().contains("yes"));
    assert_eq!(seen.first, First::Trial, "nothing started, so nothing was shown yet");
    assert_eq!(seen.usage.trigger.today, 0, "a run that waits for a yes asked no model, and no limit counts it");
    assert_eq!(rig.agents.asked(), 0);
}

#[test]
fn what_cannot_be_used_is_why_nothing_can_start_and_a_change_is_told_before_it_is_taken() {
    let rig = Rig::new("preview-revoked");
    let id = rig.trigger("every 1h");
    rig.run(|process| rig.arm(process, &id, T0));
    let owner = rig.world.owner.clone();
    let revision = rig.world.people.read().get(&owner).unwrap().revision;
    let project = rig.book().get(&id).unwrap().project.clone();
    rig.world.people.revoke_project(&owner, revision, &project).unwrap();
    let seen = shown(&rig, &id, T0 + 10);
    assert!(matches!(seen.who, Who::Cannot(Barred::Scope(_))), "{:?}", seen.who);
    assert!(matches!(seen.charge.by_hand, Err(Stop::Cannot(Barred::Scope(_)))), "{:?}", seen.charge);
    assert!(!seen.charge.by_hand.as_ref().unwrap_err().words().is_empty());
    assert_eq!(seen.differs, None, "nobody is named, so nothing is compared");

    let mut rig = Rig::new("preview-account");
    let id = rig.trigger("every 1h");
    rig.run(|process| rig.arm(process, &id, T0));
    assert_eq!(shown(&rig, &id, T0 + 10).differs, None);
    rig.account = "personal".into();
    let seen = shown(&rig, &id, T0 + 20);
    let Who::Ready(stand) = &seen.who else { panic!("{:?}", seen.who) };
    assert_eq!(stand.account, "personal", "what would run is told as it is now");
    assert_eq!(seen.differs, Some("the account the agent is signed in as"), "and so is what is not what a person said yes to");
    rig.run(|process| process.driver.step(T0 + HOUR));
    let paused = shown(&rig, &id, T0 + HOUR + 10);
    assert_eq!(paused.first, First::Paused(Pause::Changed));
    assert_eq!(paused.differs, Some("the account the agent is signed in as"));
    rig.run(|process| process.driver.resume(&id, T0 + HOUR + 20)).unwrap();
    let resumed = shown(&rig, &id, T0 + HOUR + 30);
    assert_eq!((resumed.first, resumed.differs), (First::Running, None), "a person's yes takes it as it is");
}

#[test]
fn a_budget_that_is_spent_is_why_nothing_can_start_and_no_limit_is_blamed() {
    let rig = Rig::new("preview-budget");
    let id = rig.trigger("every 1h");
    rig.budget.spend_all("the budget of this project is used up");
    let seen = shown(&rig, &id, T0);
    assert!(matches!(seen.who, Who::Cannot(Barred::Budget(_))), "{:?}", seen.who);
    assert!(matches!(seen.charge.by_hand, Err(Stop::Cannot(Barred::Budget(_)))));
    assert_eq!(seen.usage.trigger.today, 0, "a spent budget is not a run that was used");
}

#[test]
fn a_failed_trial_requires_a_new_success_before_activation() {
    let rig = Rig::new("preview-retry");
    let id = rig.trigger("every 1h");
    rig.run(|process| {
        process.driver.run_now(&id, Cause::Trial, T0).unwrap();
        rig.end(&rig.task_of(&id, 1), How::Failed("build failed"));
        process.driver.settle(T0 + 5);
        assert_eq!(process.driver.enable(&id, T0 + 6), Err(super::Fault::NotTrialled));
    });
    assert_eq!(shown(&rig, &id, T0 + 7).first, First::Trial);
    rig.run(|process| {
        process.driver.run_now(&id, Cause::Trial, T0 + 10).unwrap();
        rig.end(&rig.task_of(&id, 2), How::Done("checked"));
        process.driver.settle(T0 + 15);
    });
    assert_eq!(shown(&rig, &id, T0 + 16).first, First::SwitchOn);
    assert!(!rig.book().get(&id).unwrap().is_enabled());
    rig.run(|process| process.driver.enable(&id, T0 + 20)).unwrap();
    assert_eq!(rig.agents.asked(), 2);
}

#[test]
fn preview_after_rollback_matches_the_first_tick_after_resume() {
    let rig = Rig::new("preview-rollback");
    let id = rig.trigger("every 43m");
    let interval = 43 * 60;
    let due = T0 + interval;
    rig.run(|process| {
        rig.arm(process, &id, T0);
        assert!(matches!(process.driver.step(due).woke.as_slice(), [(_, Woke::Started { .. })]));
        process.driver.pause(&id, due + 4).unwrap();
    });
    let earlier = due - 713;
    let expected = due + interval;
    assert_eq!(next_of(&shown(&rig, &id, earlier))[0], expected);
    rig.run(|process| process.driver.resume(&id, earlier)).unwrap();
    assert_eq!(next_of(&shown(&rig, &id, earlier))[0], expected);
}

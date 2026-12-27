//! Taking a place for a run, including a persisted switch that may change before the claim.

use super::claim::{Advance, Decision, Granted, Want};
use super::event::{GITHUB_MEMORY, files_key, github_key};
use super::fixtures::{T0, bare, bare_trigger, finish, someone, time_want};
use super::limits::{Active, Caps, Held};
use super::record::{Cause, Missed, Pause, Quota, Skip, Stage, State};
use super::{DAY, Fault};
use crate::gitops::PrEvent;

fn skipped(book: &super::book::Book) -> usize {
    book.receipts().iter().filter(|receipt| receipt.stage == Stage::Skipped).count()
}

fn plenty() -> Quota {
    Quota { per_day: 24, at_once: 3, minutes: 30 }
}

#[test]
fn a_trigger_that_is_off_is_not_woken_and_nothing_is_written() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let at = book.slot(&id).unwrap();
    book.trigger_mut(at).state = State::Disabled;
    let want = time_want(&book, &id, T0 + 3600);
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Quiet("the trigger is switched off"));
    assert!(book.receipts().is_empty());
    assert_eq!(book.get(&id).unwrap().cursor.handled, Some(T0), "and the cursor did not move");
}

#[test]
fn a_paused_trigger_and_a_done_one_are_left_alone() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    book.pause(&id, Pause::Manual, "paused by you", T0).unwrap();
    let want = time_want(&book, &id, T0 + 3600);
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Quiet("the trigger is paused"));
    let at = book.slot(&id).unwrap();
    book.trigger_mut(at).state = State::Done { at: T0 };
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Quiet("the trigger is done"));
    assert!(book.receipts().is_empty());
}

#[test]
fn a_moment_is_handled_once() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let want = time_want(&book, &id, T0 + 3600);
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Go(Granted { trigger: id.clone(), n: 1 }));
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 3601).unwrap(), Decision::Duplicate, "the same delivery again");
    assert_eq!(book.receipts().len(), 1);
    assert_eq!(book.get(&id).unwrap().cursor.handled, Some(T0 + 3600));
}

#[test]
fn an_earlier_moment_after_a_later_one_is_the_same_moment_when_the_clock_was_put_back() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let later = time_want(&book, &id, T0 + 7200);
    assert!(matches!(book.decide(&later, &Caps::default(), T0 + 7200).unwrap(), Decision::Go(_)));
    finish(&mut book, &id, 1);
    let earlier = time_want(&book, &id, T0 + 3600);
    assert_eq!(book.decide(&earlier, &Caps::default(), T0 + 3600).unwrap(), Decision::Duplicate);
    assert_eq!(book.receipts().len(), 1);
}

#[test]
fn a_run_by_hand_is_allowed_while_it_is_off_and_never_when_it_is_done() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let at = book.slot(&id).unwrap();
    book.trigger_mut(at).state = State::Disabled;
    let by_hand = |book: &super::book::Book, key: &str| Want {
        cause: Cause::Manual,
        key: key.to_string(),
        advance: Advance::Nothing,
        ..time_want(book, &id, 0)
    };
    let want = by_hand(&book, "hand:1");
    assert!(matches!(book.decide(&want, &Caps::default(), T0).unwrap(), Decision::Go(_)));
    book.trigger_mut(at).state = State::Done { at: T0 };
    let want = by_hand(&book, "hand:2");
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 1).unwrap(), Decision::Quiet("the trigger is done"));
}

#[test]
fn what_was_seen_of_an_older_form_of_the_trigger_does_not_wake_the_newer() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let mut want = time_want(&book, &id, T0 + 3600);
    want.seen += 1;
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Quiet(_)));
    assert!(book.receipts().is_empty());
}

#[test]
fn the_days_runs_of_a_trigger_are_counted_and_a_held_moment_is_one_line_that_is_used_up() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota { per_day: 2, at_once: 3, minutes: 30 });
    let caps = Caps::default();
    for k in 1..=2 {
        let due = T0 + k * 3600;
        let want = time_want(&book, &id, due);
        assert!(matches!(book.decide(&want, &caps, due).unwrap(), Decision::Go(_)));
        finish(&mut book, &id, k as u64);
    }
    let due = T0 + 3 * 3600;
    let want = time_want(&book, &id, due);
    assert_eq!(book.decide(&want, &caps, due).unwrap(), Decision::Held(Held::TriggerDay { most: 2 }));
    assert_eq!(skipped(&book), 1);
    assert_eq!(book.decide(&want, &caps, due + 1).unwrap(), Decision::Duplicate, "a held moment is used up: it does not come again");
    assert_eq!(skipped(&book), 1, "and says so once");
    let next = time_want(&book, &id, T0 + 4 * 3600);
    assert_eq!(book.decide(&next, &caps, T0 + 4 * 3600).unwrap(), Decision::Held(Held::TriggerDay { most: 2 }));
    assert_eq!(skipped(&book), 1, "the same reason again is the same line");
    let last = book.receipts().last().unwrap();
    assert_eq!((last.stage, last.skip, last.repeats), (Stage::Skipped, Some(Skip::Limit), 1), "and it counts the moment that it covered");
    let tomorrow = T0 + 3600 + DAY + 3600;
    let later = time_want(&book, &id, tomorrow);
    assert!(matches!(book.decide(&later, &caps, tomorrow).unwrap(), Decision::Go(_)), "the day is a window that moves, and the first run has left it");
}

#[test]
fn a_hold_that_lasts_is_one_line_however_many_moments_it_covers_and_a_run_between_makes_a_new_one() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let first = time_want(&book, &id, T0 + 3600);
    assert!(matches!(book.decide(&first, &Caps::default(), T0 + 3600).unwrap(), Decision::Go(_)));
    for k in 2..=6 {
        let due = T0 + k * 3600;
        let want = time_want(&book, &id, due);
        assert_eq!(book.decide(&want, &Caps::default(), due).unwrap(), Decision::Held(Held::AtOnce { most: 1 }));
    }
    assert_eq!(skipped(&book), 1);
    assert_eq!(book.receipts().last().unwrap().repeats, 4, "five moments passed: one line, and it says four more");
    finish(&mut book, &id, 1);
    let want = time_want(&book, &id, T0 + 7 * 3600);
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 7 * 3600).unwrap(), Decision::Go(_)));
    let want = time_want(&book, &id, T0 + 8 * 3600);
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 8 * 3600).unwrap(), Decision::Held(_)));
    assert_eq!(skipped(&book), 2, "a hold after a run is a line of its own");
}

#[test]
fn a_run_stamped_in_the_future_counts_as_made_now() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota { per_day: 1, at_once: 3, minutes: 30 });
    let want = time_want(&book, &id, T0 + 3600);
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Go(_)));
    finish(&mut book, &id, 1);
    let next = time_want(&book, &id, T0 + 7200);
    assert_eq!(book.decide(&next, &Caps::default(), T0).unwrap(), Decision::Held(Held::TriggerDay { most: 1 }), "a clock that goes back hands out no new day");
}

#[test]
fn a_run_that_is_not_over_holds_the_next_as_busy() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let first = time_want(&book, &id, T0 + 3600);
    assert!(matches!(book.decide(&first, &Caps::default(), T0 + 3600).unwrap(), Decision::Go(_)));
    let second = time_want(&book, &id, T0 + 7200);
    let held = Held::AtOnce { most: 1 };
    assert_eq!(book.decide(&second, &Caps::default(), T0 + 7200).unwrap(), Decision::Held(held));
    assert_eq!(held.skip(), Skip::Busy);
    assert!(held.passes());
}

#[test]
fn a_run_that_waits_for_a_yes_holds_what_comes_and_does_not_pass_by_itself() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let first = time_want(&book, &id, T0 + 3600);
    assert!(matches!(book.decide(&first, &Caps::default(), T0 + 3600).unwrap(), Decision::Go(_)));
    let slot = book.receipt_slot(&id, 1).unwrap();
    book.receipt_mut(slot).stage = Stage::Waiting;
    let second = time_want(&book, &id, T0 + 7200);
    assert_eq!(book.decide(&second, &Caps::default(), T0 + 7200).unwrap(), Decision::Held(Held::WaitsForYes));
    assert!(!Held::WaitsForYes.passes());
    assert_eq!(book.receipts().iter().filter(|receipt| receipt.stage != Stage::Skipped).count(), 1, "nothing piles up behind a yes that nobody has said");
}

#[test]
fn the_tasks_that_the_task_layer_says_are_going_count_whoever_asked_for_them() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let mut want = time_want(&book, &id, T0 + 3600);
    want.active = Active { trigger: 1, assistant: 1, all: 1 };
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Held(Held::AtOnce { most: 1 }));
    assert!(book.receipts().iter().all(|receipt| receipt.stage == Stage::Skipped), "no place was taken");
}

#[test]
fn helpers_and_children_of_an_assistant_hold_its_background_runs_at_once() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let mut want = time_want(&book, &id, T0 + 3600);
    want.active = Active { trigger: 0, assistant: 3, all: 3 };
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 3600).unwrap(), Decision::Held(Held::AssistantAtOnce { most: 3 }));
    let mut want = time_want(&book, &id, T0 + 7200);
    want.active = Active { trigger: 0, assistant: 0, all: 6 };
    assert_eq!(book.decide(&want, &Caps::default(), T0 + 7200).unwrap(), Decision::Held(Held::PersonAtOnce { most: 6 }));
}

#[test]
fn the_day_is_counted_across_all_the_triggers_of_an_assistant_and_of_a_person() {
    let mut book = bare();
    let first = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let second = bare_trigger(&mut book, &someone(), "every 2h", plenty());
    for k in 1..=2 {
        let due = T0 + k * 3600;
        let want = time_want(&book, &first, due);
        assert!(matches!(book.decide(&want, &Caps::default(), due).unwrap(), Decision::Go(_)));
        finish(&mut book, &first, k as u64);
    }
    let due = T0 + 3 * 3600;
    let want = time_want(&book, &second, due);
    let caps = Caps { assistant_per_day: 2, ..Caps::default() };
    assert_eq!(book.decide(&want, &caps, due).unwrap(), Decision::Held(Held::AssistantDay { most: 2 }));
    let due = T0 + 4 * 3600;
    let want = time_want(&book, &second, due);
    let caps = Caps { person_per_day: 2, ..Caps::default() };
    assert_eq!(book.decide(&want, &caps, due).unwrap(), Decision::Held(Held::PersonDay { most: 2 }));
}

#[test]
fn a_change_of_files_that_is_held_stays_a_change_and_is_said_once() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "on file_changed \"src/**/*.rs\" debounce 30s", Quota::default());
    let files = |book: &super::book::Book, fingerprint: &str| Want {
        cause: Cause::Files,
        key: files_key(fingerprint),
        advance: Advance::Baseline(fingerprint.to_string()),
        defer: true,
        ..time_want(book, &id, 0)
    };
    let first = files(&book, "one");
    assert!(matches!(book.decide(&first, &Caps::default(), T0).unwrap(), Decision::Go(_)));
    assert_eq!(book.get(&id).unwrap().cursor.baseline.as_deref(), Some("one"));
    let second = files(&book, "two");
    assert_eq!(book.decide(&second, &Caps::default(), T0 + 60).unwrap(), Decision::Held(Held::AtOnce { most: 1 }));
    assert_eq!(book.get(&id).unwrap().cursor.baseline.as_deref(), Some("one"), "it is not used up: it is taken when there is room");
    assert_eq!(book.decide(&second, &Caps::default(), T0 + 120).unwrap(), Decision::Held(Held::AtOnce { most: 1 }));
    assert_eq!(skipped(&book), 1, "and it says so once");
    finish(&mut book, &id, 1);
    assert!(matches!(book.decide(&second, &Caps::default(), T0 + 180).unwrap(), Decision::Go(_)));
    assert_eq!(book.get(&id).unwrap().cursor.baseline.as_deref(), Some("two"));
    assert_eq!(book.decide(&second, &Caps::default(), T0 + 240).unwrap(), Decision::Duplicate, "files that are the baseline are no change");
}

#[test]
fn held_pull_requests_stay_consumed_when_capacity_returns() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "on github pr_opened", plenty());
    let news = |number| Want {
        cause: Cause::Github { event: "pr_opened".to_string(), number },
        key: github_key(PrEvent::Opened, number),
        advance: Advance::Nothing,
        memory: GITHUB_MEMORY,
        ..time_want(&book, &id, 0)
    };
    let deliveries = [news(7), news(8)];
    let full = Caps { person_at_once: 0, ..Caps::default() };
    for want in &deliveries {
        assert!(matches!(book.decide(want, &full, T0).unwrap(), Decision::Held(_)));
    }
    for want in &deliveries {
        assert_eq!(book.decide(want, &Caps::default(), T0 + 1).unwrap(), Decision::Duplicate);
    }
    assert_eq!(skipped(&book), 2);
    assert!(matches!(book.decide(&deliveries[0], &Caps::default(), T0 + GITHUB_MEMORY).unwrap(), Decision::Go(_)));
}

#[test]
fn news_of_a_pull_request_that_is_heard_again_is_the_same_news() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "on github pr_opened", plenty());
    let news = |book: &super::book::Book| Want {
        cause: Cause::Github { event: "pr_opened".to_string(), number: 7 },
        key: github_key(PrEvent::Opened, 7),
        advance: Advance::Nothing,
        memory: GITHUB_MEMORY,
        ..time_want(book, &id, 0)
    };
    assert!(matches!(book.decide(&news(&book), &Caps::default(), T0).unwrap(), Decision::Go(_)));
    assert_eq!(book.decide(&news(&book), &Caps::default(), T0 + 60).unwrap(), Decision::Duplicate);
    assert_eq!(book.receipt(&id, 1).unwrap().repeats, 1, "it is counted, and nothing woke");
    assert_eq!(book.receipts().len(), 1);
    finish(&mut book, &id, 1);
    let much_later = T0 + GITHUB_MEMORY + 1;
    assert_eq!(book.decide(&news(&book), &Caps::default(), much_later).unwrap(), Decision::Go(Granted { trigger: id.clone(), n: 2 }), "after a while it is news again");
}

#[test]
fn moments_that_were_missed_are_one_line_and_one_offer_and_a_run_answers_it() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    book.missed(&id, T0 + 5 * 3600, 4, false, T0 + 5 * 3600 + 1800).unwrap();
    book.missed(&id, T0 + 9 * 3600, 3, false, T0 + 9 * 3600 + 1800).unwrap();
    assert_eq!(book.receipts().len(), 1, "one line, not a line for each");
    let line = &book.receipts()[0];
    assert_eq!((line.stage, line.skip), (Stage::Skipped, Some(Skip::Missed)));
    assert_eq!(book.get(&id).unwrap().cursor.missed, Some(Missed { from: T0 + 5 * 3600, to: T0 + 9 * 3600, count: 9 }));
    assert_eq!(book.get(&id).unwrap().cursor.handled, Some(T0 + 9 * 3600), "the latest is handled so that none comes after it");
    let want = time_want(&book, &id, T0 + 10 * 3600);
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 10 * 3600).unwrap(), Decision::Go(_)));
    assert_eq!(book.get(&id).unwrap().cursor.missed, None);
}

#[test]
fn a_one_time_moment_that_was_missed_is_done_and_never_run_late() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    book.missed(&id, T0 + 3600, 0, true, T0 + 7200).unwrap();
    assert!(matches!(book.get(&id).unwrap().state, State::Done { .. }));
    let want = time_want(&book, &id, T0 + 7200);
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 7200).unwrap(), Decision::Quiet(_)));
}

#[test]
fn the_number_of_a_wake_is_never_given_twice() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let mut seen = Vec::new();
    for k in 1..=3 {
        let due = T0 + k * 3600;
        let want = time_want(&book, &id, due);
        match book.decide(&want, &Caps::default(), due).unwrap() {
            Decision::Go(granted) => seen.push(granted.n),
            other => panic!("{other:?}"),
        }
        finish(&mut book, &id, k as u64);
    }
    assert_eq!(seen, [1, 2, 3]);
    assert_eq!(book.get(&id).unwrap().cursor.seq, 3);
}

#[test]
fn an_unknown_trigger_is_a_fault_and_not_a_wake() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota::default());
    let mut want = time_want(&book, &id, T0 + 3600);
    want.trigger = super::record::TriggerId::fresh(|_| false).unwrap();
    assert!(matches!(book.decide(&want, &Caps::default(), T0), Err(Fault::Unknown(_))));
}

#[test]
fn a_landed_claim_still_holds_the_last_place_with_an_older_task_snapshot() {
    let mut book = bare();
    let assistant = someone();
    let first = bare_trigger(&mut book, &assistant, "every 1h", plenty());
    let second = bare_trigger(&mut book, &assistant, "every 2h", plenty());
    let launch = time_want(&book, &first, T0 + 3600);
    let next = time_want(&book, &second, T0 + 7200);
    let caps = Caps { assistant_at_once: 1, ..Caps::default() };
    assert!(matches!(book.decide(&launch, &caps, T0 + 3600).unwrap(), Decision::Go(_)));
    let slot = book.receipt_slot(&first, 1).unwrap();
    book.receipt_mut(slot).stage = Stage::Running;
    assert_eq!(book.decide(&next, &caps, T0 + 7200).unwrap(), Decision::Held(Held::AssistantAtOnce { most: 1 }));
    finish(&mut book, &first, 1);
    assert_eq!(book.decide(&next, &caps, T0 + 7201).unwrap(), Decision::Duplicate);
    let later = time_want(&book, &second, T0 + 14400);
    assert!(matches!(book.decide(&later, &caps, T0 + 14400).unwrap(), Decision::Go(_)));
}

#[test]
fn an_outstanding_claim_and_a_different_active_task_use_both_trigger_places() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota { at_once: 2, ..plenty() });
    let first = time_want(&book, &id, T0 + 3600);
    let caps = Caps::default();
    assert!(matches!(book.decide(&first, &caps, T0 + 3600).unwrap(), Decision::Go(_)));
    let mut next = time_want(&book, &id, T0 + 7200);
    next.active = Active { trigger: 1, assistant: 1, all: 1 };
    let used = super::limits::usage(&book, book.get(&id).unwrap(), &next.active, &caps, T0 + 7200);
    assert_eq!(used.trigger.going, 2);
    assert_eq!(book.decide(&next, &caps, T0 + 7200).unwrap(), Decision::Held(Held::AtOnce { most: 2 }));
    assert_eq!(book.decide(&next, &caps, T0 + 7201).unwrap(), Decision::Duplicate);
}

#[test]
fn a_parallel_result_does_not_authorize_repeating_an_unresolved_launch() {
    let mut book = bare();
    let owner = someone();
    let id = bare_trigger(&mut book, &owner, "every 1h", plenty());
    let other = bare_trigger(&mut book, &owner, "every 1h", plenty());
    let caps = Caps::default();
    let due = T0 + 3600;
    let first = time_want(&book, &id, due);
    let Decision::Go(early) = book.decide(&first, &caps, due).unwrap() else { panic!() };
    let later = time_want(&book, &id, due + 3600);
    let Decision::Go(late) = book.decide(&later, &caps, due + 3600).unwrap() else { panic!() };
    finish(&mut book, &id, late.n);
    let slot = book.receipt_slot(&id, early.n).unwrap();
    book.receipt_mut(slot).stage = Stage::Unproven;
    let now = due + 3617;
    let manual = |book: &super::book::Book, trigger| {
        let mut want = time_want(book, trigger, now);
        want.cause = Cause::Manual;
        want.advance = Advance::Nothing;
        want
    };
    let check = manual(&book, &id);
    assert!(matches!(book.decide(&check, &caps, now).unwrap(), Decision::Quiet(_)));
    assert!(matches!(book.decide(&manual(&book, &other), &caps, now).unwrap(), Decision::Go(_)));
    finish(&mut book, &id, early.n);
    assert!(matches!(book.decide(&check, &caps, now).unwrap(), Decision::Go(_)));
}

#[test]
fn the_switch_is_reopened_before_consuming_a_wake() {
    let dir = crate::testkit::scratch::fresh("claim-availability");
    let mut book = bare();
    let owner = someone();
    let peer = crate::assistants::id::AssistantId::fresh(|one| one == &owner).unwrap();
    let id = bare_trigger(&mut book, &owner, "every 1h", plenty());
    let other = bare_trigger(&mut book, &peer, "every 1h", plenty());
    let want = time_want(&book, &id, T0 + 3600);
    let caps = Caps::default();
    let before = book.get(&id).unwrap().clone();
    let save = |pause| crate::assistant_availability::save(&dir, owner.as_str(), pause).unwrap();
    save(true);
    for cause in [want.cause.clone(), Cause::Files, Cause::Github { event: String::new(), number: 2 }, Cause::Manual] {
        let request = Want { cause, advance: Advance::Nothing, ..want.clone() };
        assert!(matches!(book.decide_in(&request, &caps, T0 + 3600, &dir).unwrap(), Decision::Quiet(_)));
    }
    assert_eq!(book.get(&id), Some(&before));
    assert!(book.receipts().is_empty());
    let independent = time_want(&book, &other, T0 + 3600);
    assert!(matches!(book.decide_in(&independent, &caps, T0 + 3600, &dir).unwrap(), Decision::Go(_)));
    save(false);
    let stale = time_want(&book, &id, 0);
    assert!(matches!(book.decide_in(&stale, &caps, T0 + 3600, &dir).unwrap(), Decision::Quiet(_)));
    assert_eq!(book.get(&id), Some(&before));
    let now = i64::try_from(std::time::UNIX_EPOCH.elapsed().unwrap().as_secs()).unwrap().max(T0) + 3600;
    let fresh = time_want(&book, &id, now);
    assert!(matches!(book.decide_in(&fresh, &caps, now, &dir).unwrap(), Decision::Go(_)));
    save(true);
    let n = book.receipts().len();
    assert!(matches!(book.decide_in(&fresh, &caps, now + 1, &dir).unwrap(), Decision::Quiet(_)));
    assert_eq!(book.receipts().len(), n);
    save(false);
    assert!(matches!(book.decide_in(&fresh, &caps, now + 2, &dir).unwrap(), Decision::Duplicate));
}

//! What a screen is shown of a trigger: when it is next due, what the last result was, why events were left, how many times a model was really asked, what it cost and what needs a person.

use super::book::Book;
use super::claim::{Advance, Decision, Want};
use super::event::GITHUB_MEMORY;
use super::fixtures::{T0, bare, bare_trigger, finish, someone, time_want};
use super::limits::Caps;
use super::make::Edit;
use super::record::{Cause, Pause, Quota, Skip, Spent, Stage, State, TriggerId};
use super::status::{Looked, Next, Said, Status};

fn plenty() -> Quota {
    Quota { per_day: 24, at_once: 3, minutes: 30 }
}

fn shown(book: &Book, id: &TriggerId, now: i64) -> Status {
    book.status(id, now, Looked::default()).unwrap()
}

/// Wakes the trigger at the moment `due` and says it was taken.
fn woken(book: &mut Book, id: &TriggerId, due: i64) -> u64 {
    let want = time_want(book, id, due);
    match book.decide(&want, &Caps::default(), due).unwrap() {
        Decision::Go(granted) => granted.n,
        other => panic!("{other:?}"),
    }
}

/// A trigger that is on, whose only receipt is a wake that is in the stage `stage`.
fn after(stage: Stage, skip: Option<Skip>) -> (Book, TriggerId) {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = woken(&mut book, &id, T0 + 3600);
    let slot = book.receipt_slot(&id, n).unwrap();
    let line = book.receipt_mut(slot);
    line.stage = stage;
    line.skip = skip;
    (book, id)
}

fn news(book: &Book, id: &TriggerId, number: u64) -> Want {
    Want {
        cause: Cause::Github { event: "pr_opened".into(), number },
        key: format!("github:pr_opened:#{number}"),
        advance: Advance::Nothing,
        memory: GITHUB_MEMORY,
        ..time_want(book, id, 0)
    }
}

#[test]
fn a_trigger_that_is_off_says_so_and_arms_nothing() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    book.disable(&id, T0).unwrap();
    let status = shown(&book, &id, T0 + 10);
    assert_eq!((status.said, status.next, status.state), (Said::Off, Next::Off, "switched off"));
    assert!(status.last.is_none() && status.last_run.is_none());
}

#[test]
fn a_trigger_that_is_on_says_what_it_waits_for_and_when_it_is_next_due() {
    let mut book = bare();
    let time = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let files = bare_trigger(&mut book, &someone(), "on file_changed \"src/**/*.rs\" debounce 30s", plenty());
    let news = bare_trigger(&mut book, &someone(), "on github pr_opened", plenty());
    assert_eq!(shown(&book, &time, T0 + 10).next, Next::At(T0 + 3600));
    assert_eq!(shown(&book, &time, T0 + 10 * 3600).next, Next::At(T0 + 3600), "a moment that has gone by is due now, and is said so");
    assert_eq!(shown(&book, &files, T0 + 10).next, Next::Files { every: super::watch::LOOK_EVERY });
    assert_eq!(shown(&book, &news, T0 + 10).next, Next::News);
    assert_eq!(shown(&book, &time, T0 + 10).state, "on");
}

#[test]
fn a_clock_that_was_put_back_shows_the_first_unconsumed_moment() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let n = woken(&mut book, &id, T0 + 3600);
    finish(&mut book, &id, n);
    let back = T0 + 600;
    assert_eq!(shown(&book, &id, back).next, Next::At(T0 + 7200));
}

#[test]
fn an_off_paused_or_done_trigger_has_no_next_moment() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    book.pause(&id, Pause::Manual, "paused by you", T0).unwrap();
    assert_eq!(shown(&book, &id, T0 + 10).next, Next::Off);
    let at = book.slot(&id).unwrap();
    book.trigger_mut(at).state = State::Done { at: T0 };
    assert_eq!(shown(&book, &id, T0 + 10).next, Next::Off);
}

#[test]
fn what_was_left_says_why_and_the_last_run_is_still_the_last_run() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", Quota { per_day: 1, at_once: 3, minutes: 30 });
    let n = woken(&mut book, &id, T0 + 3600);
    finish(&mut book, &id, n);
    let want = time_want(&book, &id, T0 + 7200);
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 7200).unwrap(), Decision::Held(_)));
    let status = shown(&book, &id, T0 + 7200);
    let last = status.last.unwrap();
    assert_eq!((last.stage, last.skip), (Stage::Skipped, Some(Skip::Limit)));
    assert!(last.words.starts_with("a limit of runs is used"), "{}", last.words);
    assert_eq!(status.last_run.unwrap().stage, Stage::Finished, "a left event is no run");
    assert_eq!(status.said, Said::Skipped(Skip::Limit));
    assert_eq!(status.counts.held, Some((T0 + 7200, 1)));
    assert_eq!((status.counts.invoked, status.counts.skipped, status.counts.today), (1, 1, 1));
}

#[test]
fn one_word_tells_apart_what_a_person_has_to_tell_apart() {
    let table = [
        (Stage::Waiting, None, Said::WaitingForYou),
        (Stage::NeedsYou, None, Said::WaitingForYou),
        (Stage::Blocked, None, Said::WaitingForYou),
        (Stage::Unproven, None, Said::WaitingForYou),
        (Stage::Claimed, None, Said::Running),
        (Stage::Running, None, Said::Running),
        (Stage::Finished, None, Said::Finished),
        (Stage::Failed, None, Said::Failed),
        (Stage::TimedOut, None, Said::TimedOut),
        (Stage::Offline, None, Said::Offline),
        (Stage::Stopped, None, Said::Stopped),
        (Stage::Interrupted, None, Said::Stopped),
        (Stage::Skipped, Some(Skip::Missed), Said::Asleep),
        (Stage::Skipped, Some(Skip::Limit), Said::Skipped(Skip::Limit)),
        (Stage::Skipped, Some(Skip::Agent), Said::Skipped(Skip::Agent)),
        (Stage::Skipped, Some(Skip::Busy), Said::Skipped(Skip::Busy)),
    ];
    for (stage, skip, said) in table {
        let (book, id) = after(stage, skip);
        assert_eq!(shown(&book, &id, T0 + 3700).said, said, "{stage:?} {skip:?}");
    }
}

#[test]
fn a_hold_written_behind_a_run_that_waits_for_a_yes_does_not_hide_it() {
    let (mut book, id) = after(Stage::Waiting, None);
    let want = time_want(&book, &id, T0 + 7200);
    assert!(matches!(book.decide(&want, &Caps::default(), T0 + 7200).unwrap(), Decision::Held(_)));
    assert_eq!(book.receipts_of(&id).last().unwrap().stage, Stage::Skipped);
    assert_eq!(shown(&book, &id, T0 + 7300).said, Said::WaitingForYou);
    let slot = book.receipt_slot(&id, 1).unwrap();
    book.receipt_mut(slot).stage = Stage::Finished;
    assert_eq!(shown(&book, &id, T0 + 7300).said, Said::Skipped(Skip::Busy), "once it has ended, the hold is the last word");
}

#[test]
fn a_trigger_that_is_on_and_has_done_nothing_is_quiet_until_a_look_found_nothing() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "on file_changed \"src/**/*.rs\" debounce 30s", plenty());
    assert_eq!(shown(&book, &id, T0 + 10).said, Said::Quiet);
    let looked = Looked { at: T0 + 10, news: false, looks: 3, quiet: 3 };
    assert_eq!(book.status(&id, T0 + 10, looked).unwrap().said, Said::NoChange, "the files were looked at and no model was asked");
    let found = Looked { news: true, ..looked };
    assert_eq!(book.status(&id, T0 + 10, found).unwrap().said, Said::Quiet);
}

#[test]
fn a_finished_run_gives_way_to_a_look_that_found_nothing_after_it() {
    let (book, id) = after(Stage::Finished, None);
    let after_it = Looked { at: T0 + 4000, news: false, looks: 2, quiet: 2 };
    assert_eq!(book.status(&id, T0 + 4000, after_it).unwrap().said, Said::NoChange);
    let before_it = Looked { at: T0 + 100, ..after_it };
    assert_eq!(book.status(&id, T0 + 4000, before_it).unwrap().said, Said::Finished);
}

#[test]
fn a_pause_says_whose_it_is_and_what_to_do() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    book.pause(&id, Pause::Manual, "paused by you", T0).unwrap();
    assert_eq!(shown(&book, &id, T0 + 10).said, Said::PausedByYou);
    let other = bare_trigger(&mut book, &someone(), "every 2h", plenty());
    book.pause(&other, Pause::Failures, "the last 3 runs failed (x): look at their Threads, then resume it", T0).unwrap();
    let status = shown(&book, &other, T0 + 10);
    assert_eq!(status.said, Said::Paused(Pause::Failures));
    let (why, words) = status.paused.unwrap();
    assert_eq!(why, Pause::Failures);
    assert!(words.contains("resume"), "{words}");
}

#[test]
fn a_computer_that_slept_is_asleep_and_not_failed() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    book.missed(&id, T0 + 9 * 3600, 8, false, T0 + 9 * 3600 + 60).unwrap();
    let status = shown(&book, &id, T0 + 9 * 3600 + 60);
    assert_eq!(status.said, Said::Asleep);
    assert_eq!((status.failures, status.counts.invoked), (0, 0), "nothing was asked of a model and nothing failed");
    assert_eq!(status.state, "on");
    assert_eq!(status.missed.map(|missed| missed.count), Some(9));
}

#[test]
fn the_counts_are_the_times_a_model_was_really_asked() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "on github pr_opened", plenty());
    let first = news(&book, &id, 7);
    assert!(matches!(book.decide(&first, &Caps::default(), T0 + 10).unwrap(), Decision::Go(_)));
    finish(&mut book, &id, 1);
    assert_eq!(book.decide(&first, &Caps::default(), T0 + 20).unwrap(), Decision::Duplicate);
    let second = news(&book, &id, 8);
    assert!(matches!(book.decide(&second, &Caps::default(), T0 + 30).unwrap(), Decision::Go(_)));
    let slot = book.receipt_slot(&id, 2).unwrap();
    book.receipt_mut(slot).stage = Stage::Waiting;
    let third = news(&book, &id, 9);
    assert!(matches!(book.decide(&third, &Caps::default(), T0 + 40).unwrap(), Decision::Held(_)));
    let counts = shown(&book, &id, T0 + 50).counts;
    assert_eq!(counts.invoked, 1, "of four pieces of news, one asked a model: the repeat, the run that waits for a yes and the one that was left asked none");
    assert_eq!((counts.repeats, counts.waiting, counts.skipped), (1, 1, 1));
}

#[test]
fn what_a_run_cost_is_only_what_was_reported() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    for k in 1..=4 {
        let n = woken(&mut book, &id, T0 + k * 3600);
        if k < 4 {
            finish(&mut book, &id, n);
        }
    }
    assert!(book.spent(&id, 1, Spent { tokens: Some(100), micro_usd: Some(5) }));
    assert!(book.spent(&id, 3, Spent { tokens: Some(50), micro_usd: None }));
    let cost = shown(&book, &id, T0 + 5 * 3600).cost;
    assert_eq!((cost.reported, cost.unreported), (2, 1), "the run that has not ended has no cost to say yet, and is not said to have hidden one");
    assert_eq!((cost.tokens, cost.micro_usd), (Some(150), Some(5)));
}

#[test]
fn a_cost_nobody_reported_is_no_cost_and_not_nothing() {
    let (book, id) = after(Stage::Finished, None);
    let cost = shown(&book, &id, T0 + 3700).cost;
    assert_eq!((cost.reported, cost.tokens, cost.micro_usd), (0, None, None));
}

#[test]
fn failures_in_a_row_are_shown_against_the_number_that_pauses() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    for k in 1..=2 {
        let n = woken(&mut book, &id, T0 + k * 3600);
        let slot = book.receipt_slot(&id, n).unwrap();
        let line = book.receipt_mut(slot);
        line.stage = Stage::Failed;
        line.why = "the agent ended with code 1".into();
    }
    let status = shown(&book, &id, T0 + 3 * 3600);
    assert_eq!((status.failures, status.guard_after), (2, 3));
}

#[test]
fn a_trial_is_shown_only_while_it_is_of_the_trigger_as_it_is() {
    let mut book = bare();
    let id = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    assert!(!shown(&book, &id, T0).tried);
    book.tried(&id, 1, T0).unwrap();
    assert!(shown(&book, &id, T0).tried);
    let revision = book.get(&id).unwrap().revision;
    book.edit(&id, revision, Edit { brief: Some("Look at something else.".into()), ..Edit::default() }, T0 + 10).unwrap();
    let status = shown(&book, &id, T0 + 10);
    assert!(!status.tried, "another brief is another trigger, and it was not tried");
    assert_eq!(status.said, Said::Off, "and it is off until it has been");
}

#[test]
fn every_trigger_is_shown_in_the_order_it_was_made_and_an_unknown_one_is_not_shown() {
    let mut book = bare();
    let first = bare_trigger(&mut book, &someone(), "every 1h", plenty());
    let second = bare_trigger(&mut book, &someone(), "every 2h", plenty());
    let all = book.statuses(T0, |_| Looked::default());
    assert_eq!(all.iter().map(|status| &status.id).collect::<Vec<_>>(), vec![&first, &second]);
    assert!(book.status(&TriggerId::fresh(|_| false).unwrap(), T0, Looked::default()).is_none());
}

#[test]
fn a_long_hold_is_consumed_once_and_a_later_claim_ends_the_offer_only_here() {
    let mut book = bare();
    let owner = someone();
    let quota = Quota { at_once: 1, ..plenty() };
    let id = bare_trigger(&mut book, &owner, "every 37m", quota);
    let other = bare_trigger(&mut book, &owner, "every 49m", quota);
    let step = 37 * 60;
    let n = woken(&mut book, &id, T0 + step);
    let mut handled = T0 + step;
    let mut total = 0;
    for passed in [6, 0, 3] {
        handled += (i64::from(passed) + 1) * step;
        let mut want = time_want(&book, &id, handled);
        want.passed = passed;
        assert!(matches!(book.decide(&want, &Caps::default(), handled).unwrap(), Decision::Held(_)));
        assert_eq!(book.decide(&want, &Caps::default(), handled).unwrap(), Decision::Duplicate);
        total += passed + 1;
        let status = shown(&book, &id, handled);
        assert_eq!((status.counts.held, status.counts.skipped, status.counts.repeats), (Some((handled, total)), total, 0));
        assert_eq!(status.next, Next::At(handled + step));
        assert_eq!(shown(&book, &other, handled).counts.held, None);
    }
    finish(&mut book, &id, n);
    assert_eq!(shown(&book, &id, handled).counts.held, Some((handled, total)));
    let mut check = time_want(&book, &id, handled);
    check.cause = Cause::Manual;
    check.advance = Advance::Nothing;
    check.key = format!("hand:{}", handled + 1);
    check.passed = 0;
    assert!(matches!(book.decide(&check, &Caps::default(), handled + 1).unwrap(), Decision::Go(_)));
    let checked = shown(&book, &id, handled + 2);
    check.key = format!("hand:{}", handled + 2);
    assert!(matches!(book.decide(&check, &Caps::default(), handled + 2).unwrap(), Decision::Held(_)));
    assert_eq!((checked.counts.held, checked.next), (None, Next::At(handled + step)));
}

#[test]
fn a_check_cannot_overlap_an_unresolved_claim_even_with_parallel_slots() {
    let (mut book, id) = after(Stage::Claimed, None);
    let mut check = time_want(&book, &id, T0 + 3682);
    check.cause = Cause::Manual;
    check.advance = Advance::Nothing;
    let slot = book.receipt_slot(&id, 1).unwrap();
    for stage in [Stage::Claimed, Stage::Running, Stage::Unproven] {
        book.receipt_mut(slot).stage = stage;
        assert!(matches!(book.decide(&check, &Caps::default(), T0 + 3682).unwrap(), Decision::Quiet(_)));
    }
    book.receipt_mut(slot).stage = Stage::Failed;
    assert!(matches!(book.decide(&check, &Caps::default(), T0 + 3683).unwrap(), Decision::Go(_)));
    assert_eq!(book.receipts_of(&id).count(), 2);
}

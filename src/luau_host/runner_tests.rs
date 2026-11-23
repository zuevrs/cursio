//! A plugin of Luau code under the circuit breaker: the waits and the trip that a program has, the same words for a failure, and no failure counted for an error that a
//! script raised in a call and the plugin lived through. Time is given to the runner (`now`), so no test waits for a second; only the deadlines of the VM are real, and they
//! are the short ones of `quick`.

use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use super::runner::{Cost, Phase, Runner, Standing, cost};
use super::support::{answer_of, plugin, quick};
use super::told::of_failure;
use super::{Failure, Limits, Spec};
use crate::plugin_host::Budgets;
use crate::plugin_proto::{ERR_BAD_PARAMS, ERR_CAP_REACHED, ERR_REFUSED, ERR_TIMEOUT, ERR_UNKNOWN_METHOD, PluginStatus};

const SECOND: Duration = Duration::from_secs(1);

/// A plugin that answers, hangs, raises, grows too big and answers with what cannot cross, on request.
const PLUGIN: &str = "function ok() return 1 end
function spin() while true do end end
function boom() error('it broke') end
function big() return string.rep('x', 100 * 1024 * 1024) end
function unsendable() return print end";

/// A runner of a plugin made of these files, started from `Spec`s that have these limits.
fn runner_of(name: &str, files: &[(&str, &str)], limits: Limits, budgets: Budgets) -> Runner {
    let folder = plugin(name, files);
    Runner::new(budgets, move || {
        let mut spec = Spec::new("runner", folder.clone());
        spec.limits = limits.clone();
        spec
    })
}

fn waiting_until(runner: &Runner) -> Instant {
    match runner.standing() {
        Standing::Waiting { at, .. } => at,
        other => panic!("not waiting: {other:?}"),
    }
}

#[test]
fn a_plugin_that_runs_out_of_time_is_started_again_after_a_second_then_after_two_and_the_third_in_a_minute_keeps_it_down() {
    let start = Instant::now();
    // The window of the breaker is made long, so that what a failure is forgotten for at the end of this test is the turning on and not the time that has passed.
    let budgets = Budgets { failure_window: Duration::from_secs(100_000), ..Budgets::default() };
    let mut runner = runner_of("timeline", &[("main.luau", PLUGIN)], quick(), budgets);
    assert_eq!(runner.standing(), Standing::Off);
    runner.enable(start).expect("starts");
    assert_eq!((runner.standing(), runner.status()), (Standing::Running, PluginStatus::Running));

    let first = runner.call("spin", Json::Null, start).expect_err("it hangs");
    assert_eq!(first.code, ERR_TIMEOUT);
    assert_eq!(waiting_until(&runner), start + SECOND, "the first failure waits a second");
    assert!(matches!(runner.status(), PluginStatus::Failed(_)), "and the card says it failed, as a program's does");

    // Before the wait is over nothing starts it, and a call is refused in words that say it is down.
    runner.tick(start + SECOND / 2);
    assert!(matches!(runner.standing(), Standing::Waiting { .. }));
    let refused = runner.call("ok", Json::Null, start + SECOND / 2).expect_err("it is down");
    assert_eq!(refused.code, ERR_REFUSED);
    assert!(refused.words.contains("started again soon"), "{refused}");
    runner.tick(start + SECOND);
    assert_eq!(runner.standing(), Standing::Running);
    assert_eq!(runner.call("ok", Json::Null, start + SECOND), Ok(json!(1)), "a new VM answers");

    // The second failure waits two seconds.
    let again = start + 2 * SECOND;
    runner.call("spin", Json::Null, again).expect_err("it hangs again");
    assert_eq!(waiting_until(&runner), again + 2 * SECOND);
    runner.tick(again + 2 * SECOND);
    assert_eq!(runner.standing(), Standing::Running);

    // The third within the minute keeps it down for good.
    let third = start + 10 * SECOND;
    runner.call("spin", Json::Null, third).expect_err("it hangs a third time");
    assert!(matches!(runner.standing(), Standing::Failed { .. }));
    let later = start + 1000 * SECOND;
    runner.tick(later);
    assert!(matches!(runner.standing(), Standing::Failed { .. }), "nothing starts it again");
    let refused = runner.call("ok", Json::Null, later).expect_err("it stays down");
    assert!(refused.words.contains("stays down until it is turned off and on"), "{refused}");

    // Turned off and on it forgets what it failed.
    runner.enable(later).expect("starts");
    assert_eq!(runner.call("ok", Json::Null, later), Ok(json!(1)));
    runner.call("spin", Json::Null, later).expect_err("it hangs");
    assert_eq!(waiting_until(&runner), later + SECOND, "the first failure of a new life, not the fourth");
}

#[test]
fn an_error_that_a_script_raises_in_a_call_is_told_to_the_caller_and_the_plugin_stays_up() {
    let now = Instant::now();
    let mut runner = runner_of("answers", &[("main.luau", PLUGIN)], quick(), Budgets::default());
    runner.enable(now).expect("starts");
    for _ in 0..5 {
        let told = runner.call("boom", Json::Null, now).expect_err("it raises");
        assert_eq!(told.code, ERR_REFUSED);
        assert!(told.words.contains("it broke"), "{told}");
        assert_eq!(runner.standing(), Standing::Running, "more than the breaker would stand if it counted them");
    }
    assert_eq!(runner.call("nope", Json::Null, now).expect_err("no such function").code, ERR_UNKNOWN_METHOD);
    assert_eq!(runner.call("unsendable", Json::Null, now).expect_err("cannot cross").code, ERR_BAD_PARAMS);
    assert_eq!(runner.standing(), Standing::Running);
    assert_eq!(runner.call("ok", Json::Null, now), Ok(json!(1)));
}

#[test]
fn a_plugin_that_runs_out_of_memory_is_failed_like_a_program_that_grows_too_big() {
    let now = Instant::now();
    let limits = Limits { memory: 8 << 20, ..Limits::default() };
    let mut runner = runner_of("memory", &[("main.luau", PLUGIN)], limits, Budgets::default());
    runner.enable(now).expect("starts");
    let told = runner.call("big", Json::Null, now).expect_err("it grows");
    assert_eq!(told.code, ERR_CAP_REACHED);
    assert_eq!(waiting_until(&runner), now + SECOND);
    runner.tick(now + SECOND);
    assert_eq!(runner.call("ok", Json::Null, now + SECOND), Ok(json!(1)));
}

#[test]
fn a_plugin_that_does_not_load_is_started_again_twice_and_then_stays_down() {
    let start = Instant::now();
    let mut runner = runner_of("noload", &[("main.luau", "this is not luau")], Limits::default(), Budgets::default());
    let told = runner.enable(start).expect_err("it does not load");
    assert_eq!(told.code, ERR_REFUSED);
    assert_eq!(waiting_until(&runner), start + SECOND);
    runner.tick(start + SECOND);
    assert_eq!(waiting_until(&runner), start + SECOND + 2 * SECOND, "the second try failed too, and waits two seconds");
    runner.tick(start + 3 * SECOND);
    assert!(matches!(runner.standing(), Standing::Failed { .. }), "the third failure within a minute");
}

#[test]
fn a_folder_that_cannot_be_used_keeps_the_plugin_down_at_once() {
    let mut runner = runner_of("nofile", &[("other.luau", "x = 1")], Limits::default(), Budgets::default());
    let told = runner.enable(Instant::now()).expect_err("there is no entry file");
    assert_eq!(told.code, ERR_REFUSED);
    assert!(matches!(runner.standing(), Standing::Failed { .. }), "starting again would change nothing");
}

#[test]
fn the_waits_and_the_count_are_the_budgets_that_the_runner_was_given() {
    let budgets = Budgets { max_failures: 2, backoff_first: Duration::from_millis(250), ..Budgets::default() };
    let start = Instant::now();
    let mut runner = runner_of("budgets", &[("main.luau", "this is not luau")], Limits::default(), budgets);
    runner.enable(start).expect_err("it does not load");
    assert_eq!(waiting_until(&runner), start + Duration::from_millis(250));
    runner.tick(start + SECOND);
    assert!(matches!(runner.standing(), Standing::Failed { .. }), "the second failure trips it when two are the most");
}

#[test]
fn a_call_in_two_parts_is_counted_the_same_as_a_call_that_waits() {
    let now = Instant::now();
    let mut runner = runner_of("parts", &[("main.luau", PLUGIN)], quick(), Budgets::default());
    runner.enable(now).expect("starts");
    let mut pending = runner.begin("spin", Json::Null, now).expect("sent");
    let outcome = answer_of(&mut pending).expect("an answer comes");
    assert_eq!(outcome, Err(Failure::Deadline));
    assert_eq!(runner.standing(), Standing::Running, "nothing is counted until the answer is settled");
    let told = runner.settle(outcome, now).expect_err("it timed out");
    assert_eq!(told.code, ERR_TIMEOUT);
    assert_eq!(waiting_until(&runner), now + SECOND);
    assert_eq!(runner.begin("ok", Json::Null, now).err().map(|told| told.code), Some(ERR_REFUSED.to_string()), "no call is sent to a plugin that is down");
}

#[test]
fn a_plugin_that_is_turned_off_is_not_started_by_a_tick() {
    let now = Instant::now();
    let mut runner = runner_of("off", &[("main.luau", PLUGIN)], quick(), Budgets::default());
    runner.enable(now).expect("starts");
    runner.stop();
    assert_eq!((runner.standing(), runner.status()), (Standing::Off, PluginStatus::Off));
    runner.tick(now + 1000 * SECOND);
    assert_eq!(runner.standing(), Standing::Off);
    let told = runner.call("ok", Json::Null, now).expect_err("it is off");
    assert!(told.words.contains("not running"), "{told}");
}

#[test]
fn an_answer_that_comes_after_the_plugin_was_turned_off_does_not_start_it_again() {
    let now = Instant::now();
    let mut runner = runner_of("late_off", &[("main.luau", PLUGIN)], quick(), Budgets::default());
    runner.enable(now).expect("starts");
    let mut pending = runner.begin("spin", Json::Null, now).expect("sent");
    runner.stop();
    let outcome = answer_of(&mut pending).expect("an answer comes");
    assert!(outcome.is_err(), "the call that was cut off did not finish: {outcome:?}");
    runner.settle(outcome, now).expect_err("it did not finish");
    assert_eq!(runner.standing(), Standing::Off, "a plugin that a person turned off stays off");
    runner.tick(now + 1000 * SECOND);
    assert_eq!(runner.standing(), Standing::Off, "and no tick starts it");
}

#[test]
fn an_answer_that_comes_after_the_plugin_was_started_again_is_not_held_against_the_new_vm() {
    let now = Instant::now();
    let mut runner = runner_of("late_on", &[("main.luau", PLUGIN)], quick(), Budgets::default());
    runner.enable(now).expect("starts");
    let mut pending = runner.begin("spin", Json::Null, now).expect("sent");
    runner.enable(now).expect("turned off and on while the call ran");
    let outcome = answer_of(&mut pending).expect("an answer comes");
    assert!(outcome.is_err(), "the call that was cut off did not finish: {outcome:?}");
    runner.settle(outcome, now).expect_err("it did not finish");
    assert_eq!(runner.standing(), Standing::Running, "the new VM has done nothing wrong");
    assert_eq!(runner.call("ok", Json::Null, now), Ok(json!(1)));
}

#[test]
fn what_each_failure_costs_a_plugin_is_this_table() {
    use Cost::{Nothing, Permanent, Strike};
    let table = [
        (Failure::Deadline, Strike, Strike),
        (Failure::Memory, Strike, Strike),
        (Failure::Gone, Strike, Strike),
        (Failure::Files("x".into()), Permanent, Permanent),
        (Failure::Script("x".into()), Strike, Nothing),
        (Failure::Missing("x".into()), Strike, Nothing),
        (Failure::Data("x".into()), Strike, Nothing),
        (Failure::Busy, Strike, Nothing),
    ];
    for (failure, at_load, in_a_call) in table {
        assert_eq!(cost(&failure, Phase::Load), at_load, "{failure:?} at the load");
        assert_eq!(cost(&failure, Phase::Call), in_a_call, "{failure:?} in a call");
    }
}

#[test]
fn every_failure_of_a_vm_is_told_in_a_word_of_the_protocol_and_its_own_words() {
    let cases = [
        (Failure::Deadline, ERR_TIMEOUT),
        (Failure::Memory, ERR_CAP_REACHED),
        (Failure::Missing("f".into()), ERR_UNKNOWN_METHOD),
        (Failure::Data("d".into()), ERR_BAD_PARAMS),
        (Failure::Script("s".into()), ERR_REFUSED),
        (Failure::Files("f".into()), ERR_REFUSED),
        (Failure::Busy, ERR_REFUSED),
        (Failure::Gone, ERR_REFUSED),
    ];
    for (failure, code) in cases {
        let told = of_failure(&failure);
        assert_eq!(told.code, code, "{failure:?}");
        assert_eq!(told.words, failure.to_string(), "{failure:?}");
        assert_eq!(told.to_string(), format!("{code}: {failure}"));
    }
}

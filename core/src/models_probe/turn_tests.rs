//! The asks of a run for one agent (`Turn`): the first, the window's own second try after the pause, and a person's `Try again`; the longer limit of the first read where no list is known; and what the
//! timetable is told of each state (`standing`). A read runs through a program that stands in (a card of the test's own whose program is not there, or a script), never an agent.

use super::schedule::{MOST_TRIES, RETRY_PAUSE, State};
use super::*;

const A_WEEK: Duration = STALE_AFTER;

/// A card of the test's own: omp's, with a key that no other test has and the way to read that the test names.
fn card_of(key: &'static str, how: ModelList) -> &'static VendorSpec {
    let mut spec = *crate::vendors::by_key("omp").expect("omp is a card").spec();
    spec.key = key;
    spec.model_list = how;
    Box::leak(Box::new(spec))
}

fn command_card(key: &'static str) -> &'static VendorSpec {
    // The program is omp's own name, which no folder of the test has: the read fails at once with `not found`.
    card_of(key, ModelList::Command { argv: &["models"], parse: Parse::Slugs })
}

#[test]
fn the_first_read_of_an_agent_that_no_list_is_known_of_gets_the_cold_limit_and_one_that_has_a_list_the_usual() {
    let one_shot = card_of("probe-turn-cold-one-shot", ModelList::OneShot);
    let cold = ask(one_shot, "Cold", "agent acp", None, Vec::new()).expect("a job");
    assert_eq!(cold.plan.within(), COLD_ONE_SHOT_WITHIN, "a program started cold is given longer");
    let warm = card_of("probe-turn-warm-one-shot", ModelList::OneShot);
    let usual = ask(warm, "Warm", "agent acp", Some(A_WEEK), Vec::new()).expect("a list that is a week old is asked again");
    assert_eq!(usual.plan.within(), ONE_SHOT_WITHIN, "an agent that has a list is asked as it always was");
    let command = command_card("probe-turn-cold-command");
    assert_eq!(ask(command, "Cold", "", None, Vec::new()).expect("a job").plan.within(), COLD_COMMAND_WITHIN);
    let warm_command = command_card("probe-turn-warm-command");
    assert_eq!(ask(warm_command, "Warm", "", Some(A_WEEK), Vec::new()).expect("a job").plan.within(), COMMAND_WITHIN);
    assert!(COLD_ONE_SHOT_WITHIN > ONE_SHOT_WITHIN && COLD_COMMAND_WITHIN > COMMAND_WITHIN);
    // What the plan says of the cards is what it said: the plan of a card is the usual limit, and the cold one is made of it.
    let start = vec!["agent".to_string(), "acp".to_string()];
    assert_eq!(plan(one_shot, &start).cold(), Plan::OneShot { command: start.clone(), within: COLD_ONE_SHOT_WITHIN });
    assert_eq!(Plan::Nothing { why: "no way" }.cold(), Plan::Nothing { why: "no way" });
}

#[test]
fn a_read_that_failed_is_asked_again_once_by_the_window_after_the_pause_and_any_time_by_a_person() {
    let _ = logged();
    let spec = command_card("probe-turn-retry");
    let key = spec.key;
    let first = ask_turn(spec, "Retry", "", None, Vec::new(), Turn::First).expect("the first ask");
    assert!(reading(key) && pending(key));
    assert!(ask_turn(spec, "Retry", "", None, Vec::new(), Turn::First).is_none(), "a read that goes on is not asked again");
    assert!(ask_turn(spec, "Retry", "", None, Vec::new(), Turn::Press).is_none(), "nor by a press: there is nothing to try again while it goes on");
    first.run();
    assert!(!reading(key) && pending(key), "a read that failed once is one that the window will ask again");
    assert_eq!(failure(key).map(|failure| failure.tries), Some(1));

    let now = Instant::now();
    assert!(ask_turn(spec, "Retry", "", None, Vec::new(), Turn::Retry { now }).is_none(), "not before the pause is over");
    assert!(ask_turn(spec, "Retry", "", None, Vec::new(), Turn::Retry { now: now + RETRY_PAUSE - Duration::from_secs(5) }).is_none(), "not a little before");
    assert!(ask_turn(spec, "Retry", "", None, Vec::new(), Turn::First).is_none(), "and the first ask is the first only");
    let second = ask_turn(spec, "Retry", "", None, Vec::new(), Turn::Retry { now: now + RETRY_PAUSE }).expect("the second try, when the pause is over");
    assert!(reading(key), "marked as being read at once");
    second.run();
    let kept = failure(key).expect("it failed again");
    assert_eq!(kept.tries, MOST_TRIES, "two tries in all");
    assert!(!pending(key), "the window does not ask a third time by itself: the tab says why and has `Try again`");
    assert!(ask_turn(spec, "Retry", "", None, Vec::new(), Turn::Retry { now: now + RETRY_PAUSE + RETRY_PAUSE }).is_none());

    // A person's press asks at once, however many times it has been asked.
    let third = ask_turn(spec, "Retry", "", None, Vec::new(), Turn::Press).expect("a press asks again");
    third.run();
    assert_eq!(failure(key).map(|failure| failure.tries), Some(3));
    assert!(ask_turn(spec, "Retry", "", None, Vec::new(), Turn::Press).is_some(), "and again");
    assert_eq!(logged().len(), 3, "each failed read said so once in the log, with its try");
}

#[test]
fn a_retry_or_a_press_does_not_ask_where_a_list_was_kept_meanwhile_and_where_nothing_failed() {
    let spec = command_card("probe-turn-kept");
    ask(spec, "Kept", "", None, Vec::new()).expect("a job").run();
    // A Thread of the agent kept its list in the meantime: a list that is no older than a week is not asked for again by anybody.
    assert!(ask_turn(spec, "Kept", "", Some(Duration::ZERO), Vec::new(), Turn::Press).is_none());
    assert!(ask_turn(spec, "Kept", "", Some(Duration::ZERO), Vec::new(), Turn::Retry { now: Instant::now() + RETRY_PAUSE }).is_none());
    // An agent that was never asked is not one for a press or a retry.
    let never = command_card("probe-turn-never");
    assert!(ask_turn(never, "Never", "", None, Vec::new(), Turn::Press).is_none());
    assert!(ask_turn(never, "Never", "", None, Vec::new(), Turn::Retry { now: Instant::now() + RETRY_PAUSE }).is_none());
    assert!(!pending(never.key));
}

#[test]
fn the_timetable_is_told_what_each_agent_is_in_the_run() {
    let at = Instant::now();
    let unasked = command_card("probe-turn-state-unasked");
    assert_eq!(standing(unasked, "", None, at), State::Unasked);
    assert_eq!(standing(unasked, "", Some(A_WEEK), at), State::Unasked, "a list that is a week old is asked again behind itself");
    assert_eq!(standing(unasked, "", Some(Duration::from_secs(60)), at), State::Settled, "a list that is new is nothing to ask");
    // A card with no way, a read that makes a session that stays, and a one-shot that has no line to start the agent are never the window's to start.
    assert_eq!(standing(card_of("probe-turn-state-none", ModelList::None { why: "no way that leaves nothing behind is known" }), "", None, at), State::Settled);
    let once = crate::vendors::by_key("dsh").expect("dsh is a card").spec();
    assert!(matches!(plan(once, &["dsh".to_string()]), Plan::OneShotOnce { .. }));
    assert_eq!(standing(once, "dsh --acp", None, at), State::Settled, "dsh is lit by a person");
    assert_eq!(standing(card_of("probe-turn-state-no-line", ModelList::OneShot), "", None, at), State::Settled, "an agent that cannot start is not asked");
    assert_eq!(standing(card_of("probe-turn-state-line", ModelList::OneShot), "agent acp", None, at), State::Unasked);

    let spec = command_card("probe-turn-state-run");
    let job = ask(spec, "Run", "", None, Vec::new()).expect("a job");
    assert_eq!(standing(spec, "", None, at), State::Reading);
    job.run();
    assert!(matches!(standing(spec, "", None, Instant::now() + Duration::from_secs(7)), State::Failed { tries: 1, ago } if ago >= Duration::from_secs(7)));
    ask_turn(spec, "Run", "", None, Vec::new(), Turn::Press).expect("a press").run();
    assert_eq!(standing(spec, "", None, Instant::now()), State::Settled, "failed as often as the window tries by itself: a person's now");
    assert_eq!(standing(spec, "", Some(Duration::ZERO), Instant::now()), State::Settled);
    assert!(since_last_end().is_some_and(|since| since < Duration::from_secs(60)), "the timetable knows when the last read ended");
}

#[cfg(unix)]
#[test]
fn a_read_that_gave_a_list_is_settled_and_a_failed_one_that_a_thread_made_good_is_too() {
    use crate::testkit::scratch::Scratch;
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("probe-turn-ok");
    let dir = scratch.create();
    let program = dir.join("omp");
    std::fs::write(&program, "#!/bin/sh\necho anthropic/claude\necho openai/gpt-5\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let spec = command_card("probe-turn-state-ok");
    ask(spec, "Ok", "", None, vec![dir.to_path_buf()]).expect("a job").run();
    assert_eq!(standing(spec, "", None, Instant::now()), State::Settled, "a list was kept: nothing to ask");
    assert!(!pending(spec.key));
    assert_eq!(failure(spec.key), None);
}

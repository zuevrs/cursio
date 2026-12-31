//! What is shown of an agent's plan does not get worse by a refresh that fails, and a window is over at the second of its reset and not a second before: an agent that was asked and could not answer keeps
//! what it said, old by its age, and what the last run kept is read back up to the second before a reset. Every test has a thread of its own and no feed or folder of the person's: nothing asks a program
//! or an account.

use super::*;

const NOW: i64 = 1_790_000_000;

fn window(used: f32, resets_in: i64) -> Option<Window> {
    Some(Window { used, resets_at: NOW + resets_in })
}

/// What an agent told at `NOW`: the 5 hours reset in three, the week in three days.
fn told(five: f32, week: f32) -> Limits {
    Limits { pools: Vec::new(), five_hour: window(five, 3 * 3600), week: window(week, 3 * 86_400), month: None, seen_at: NOW, plan: None }
}

/// The 5 hours that a reading says were used.
fn used(told: Option<Limits>) -> Option<f32> {
    told?.five_hour.map(|window| window.used)
}

#[test]
fn a_question_that_fails_leaves_what_an_earlier_answer_said_and_the_failure_is_said_beside_it() {
    codex_ask::settle(Ok(told(61.0, 20.0)), NOW, OWN_LOGIN);
    codex_ask::settle(Err(codex_ask::Failure::Silent), NOW + 60, OWN_LOGIN);
    assert_eq!(used(codex_ask::asked(NOW + 60)), Some(61.0), "Codex: what it said stands, old by its age");
    assert!(matches!(codex_ask::ask_state(), Ask::Failed(_)), "and what went wrong is said beside it");

    antigravity_ask::settle(Ok(told(33.0, 7.0)), NOW, OWN_LOGIN);
    antigravity_ask::settle(Err(antigravity_ask::Failure::SignIn), NOW + 60, OWN_LOGIN);
    assert_eq!(used(antigravity_ask::asked(NOW + 60)), Some(33.0), "Antigravity");
    assert!(matches!(antigravity_ask::ask_state(), Ask::Failed(_)));

    cursor_ask::settle(Ok(told(44.0, 8.0)), NOW, OWN_LOGIN);
    cursor_ask::settle(Err(antigravity_ask::Failure::Silent), NOW + 60, OWN_LOGIN);
    assert_eq!(used(cursor_ask::asked(NOW + 60)), Some(44.0), "Cursor Agent");
    assert!(matches!(cursor_ask::ask_state(), Ask::Failed(_)));

    // A failure is said where a person pressed the sign, and is quiet where the window asked by itself; what was said stands either way.
    let omp = usage_ask::Which::Omp;
    usage_ask::settle(omp, Ok(told(75.0, 5.0)), NOW, false, OWN_LOGIN);
    usage_ask::settle(omp, Err(antigravity_ask::Failure::Silent), NOW + 60, false, OWN_LOGIN);
    assert_eq!((used(usage_ask::asked(omp, NOW + 60)), usage_ask::ask_state_for("omp")), (Some(75.0), Ask::Idle));
    usage_ask::settle(omp, Err(antigravity_ask::Failure::Silent), NOW + 120, true, OWN_LOGIN);
    assert_eq!(used(usage_ask::asked(omp, NOW + 120)), Some(75.0), "omp");
    assert!(matches!(usage_ask::ask_state_for("omp"), Ask::Failed(_)));
}

#[test]
fn a_window_is_live_up_to_the_second_before_its_reset_and_over_at_it_each_window_alone() {
    let limits = Limits {
        pools: Vec::new(),
        five_hour: window(10.0, 100),
        week: window(20.0, 200),
        month: window(30.0, 300),
        seen_at: NOW,
        plan: Some("pro".to_string()),
    };
    let live = |now: i64| limits.live(now).map(|live| (live.five_hour.is_some(), live.week.is_some(), live.month.is_some()));
    assert_eq!(live(NOW + 99), Some((true, true, true)), "a second before");
    assert_eq!(live(NOW + 100), Some((false, true, true)), "the 5 hours are over at the second of their reset, and the others are not");
    assert_eq!(live(NOW + 199), Some((false, true, true)));
    assert_eq!(live(NOW + 200), Some((false, false, true)), "then the week");
    assert_eq!(live(NOW + 299), Some((false, false, true)));
    assert_eq!(live(NOW + 300), None, "with every window over nothing is said, and no 0% stands in its place");
    let rest = limits.live(NOW + 150).unwrap();
    assert_eq!((rest.seen_at, rest.plan.as_deref(), rest.week.map(|week| week.used)), (NOW, Some("pro"), Some(20.0)), "what is left is what it was told, with its age and its plan");
}

#[test]
fn what_the_last_run_kept_is_read_back_up_to_the_second_before_a_reset_and_not_at_it() {
    let shown = Shown {
        codex: Some(Limits { pools: Vec::new(), five_hour: window(10.0, 100), week: window(20.0, 200), month: None, seen_at: NOW - 5, plan: None }),
        ..Shown::default()
    };
    let text = last::text_of(&shown, &Logins::none()).expect("Codex told");
    let back = |now: i64| last::read_text(&text, now, &Logins::none()).codex.map(|codex| (codex.five_hour.map(|window| window.used), codex.week.map(|window| window.used)));
    assert_eq!(back(NOW + 99), Some((Some(10.0), Some(20.0))), "a second before the reset of the 5 hours");
    assert_eq!(back(NOW + 100), Some((None, Some(20.0))), "at it the 5 hours are over, and the week stays");
    assert_eq!(back(NOW + 199), Some((None, Some(20.0))));
    assert_eq!(back(NOW + 200), None, "at the reset of the week nothing is left to read back");
}

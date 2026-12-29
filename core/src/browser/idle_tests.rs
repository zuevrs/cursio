//! `--idle MINUTES` of `cursio browser` is turned into a `Duration` by the host, which panics on a number that no clock can count (`1e30`):
//! the number is refused when the command is read, with the words of any other bad one.

use super::*;

fn plan_of(words: &str) -> Result<Plan, String> {
    plan(&words.split_whitespace().map(str::to_string).collect::<Vec<_>>())
}

#[test]
fn an_idle_time_that_no_clock_can_count_is_refused_and_one_that_it_can_is_kept() {
    for text in ["1e30", "1e18", "3.1e17", "1e400", "inf", "nan", "-5", "0", "soon"] {
        assert_eq!(plan_of(&format!("--host --idle {text}")).unwrap_err(), "--idle wants minutes", "{text}");
    }
    for (text, minutes) in [("5", 5.0), ("0.1", 0.1), ("1440", 1440.0), ("5e6", 5e6)] {
        assert_eq!(plan_of(&format!("--host --idle {text}")).unwrap().idle, minutes, "{text}");
    }
}

/// What the host does with a plan that was let through: it is a `Duration` and not a panic.
#[test]
fn every_idle_time_that_is_let_through_makes_a_duration() {
    for minutes in ["1e-6", "0.5", "30", "1e9", "2.9e17"] {
        let plan = plan_of(&format!("--host --idle {minutes}")).unwrap();
        assert!(Duration::try_from_secs_f64(plan.idle * 60.0).is_ok(), "{minutes}");
    }
}

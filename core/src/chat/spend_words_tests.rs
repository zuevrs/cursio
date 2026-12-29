//! What a goal and a Thread say of what they spent: a count that the agent did not say is not a count of nothing, and an amount that is too small for a cent is said to be less than one.

use super::*;

fn goal(used: Option<u64>, budget: Option<u64>, secs: Option<u64>) -> Goal {
    Goal { tokens_used: used, token_budget: budget, time_used_seconds: secs, ..Goal::default() }
}

#[test]
fn the_budget_of_a_goal_says_what_was_spent_of_what_it_may_and_never_makes_up_what_was_not_said() {
    // (tokens used, token budget, seconds used, the line).
    let table = [
        (Some(12_400), Some(50_000), Some(80), Some("12.4k / 50k \u{b7} 1m 20s")),
        (Some(12_400), Some(50_000), None, Some("12.4k / 50k")),
        (Some(1_500_000), Some(2_000_000), None, Some("1.5M / 2M")),
        // Spent nothing is said; spent an unknown amount is a dash and not a nought.
        (Some(0), Some(50_000), None, Some("0 / 50k")),
        (None, Some(50_000), None, Some("\u{2014} / 50k")),
        (None, Some(50_000), Some(80), Some("\u{2014} / 50k \u{b7} 1m 20s")),
        // Past the budget is said as it is.
        (Some(60_000), Some(50_000), None, Some("60k / 50k")),
        // No budget: what was spent, where it is something.
        (Some(5_000), None, None, Some("5k")),
        (Some(7), Some(0), None, Some("7")),
        (Some(0), None, None, None),
        (None, None, None, None),
        (None, Some(0), None, None),
        (None, None, Some(80), Some("1m 20s")),
        (None, None, Some(0), None),
    ];
    for (used, budget, secs, said) in table {
        assert_eq!(goal(used, budget, secs).budget_words().as_deref(), said, "used {used:?} of {budget:?} in {secs:?} s");
    }
}

#[test]
fn what_a_thread_cost_is_said_to_the_cent_and_less_than_a_cent_is_said_so() {
    // (amount, currency, the words). Mended to the new fact: from a hundred on the cost is in whole units with a comma for the thousands, as the Usage page says it (`$1,235`, no longer `$1234.57`).
    let table: [(f64, &str, Option<&str>); 17] = [
        (0.0, "USD", None),
        (-1.0, "USD", None),
        (f64::NAN, "USD", None),
        (f64::INFINITY, "USD", None),
        (0.004, "USD", Some("<$0.01")),
        (0.01, "USD", Some("$0.01")),
        (0.31, "USD", Some("$0.31")),
        (99.994, "USD", Some("$99.99")),
        (100.0, "USD", Some("$100")),
        (128.5, "USD", Some("$129")),
        (1234.567, "USD", Some("$1,235")),
        (12.5, "EUR", Some("\u{20ac}12.50")),
        (3.0, "GBP", Some("\u{a3}3.00")),
        (0.31, "usd", Some("$0.31")),
        (1.5, "cad", Some("1.50 cad")),
        (0.004, "CAD", Some("<0.01 CAD")),
        (0.0099, "USD", Some("<$0.01")),
    ];
    for (amount, currency, said) in table {
        let cost = Cost { amount, currency: currency.into() };
        assert_eq!(cost.words().as_deref(), said, "{amount} {currency}");
    }
    // The badge of a card in the rail holds a sum of dollars and spells it as the chip does.
    for amount in [0.0, 0.004, 0.01, 0.04, 0.31, 99.994, 128.5, 1234.567, f64::NAN] {
        assert_eq!(Cost::dollars(amount), Cost { amount, currency: "USD".into() }.words(), "{amount}");
    }
}

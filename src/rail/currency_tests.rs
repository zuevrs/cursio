//! Currency rule for session costs (`fix19_dsh_blue_rail_currency`): an amount counts as US dollars only when its currency is `USD`
//! (in any case) or is not given; any other currency (`CNY`, `EUR`, ...) is not shown as `$` on the rail's card, is not added to a
//! family's dollar total, and is not turned into `cost_usd` by the ACP usage parser.

use super::*;
use crate::chat::Cost;
use serde_json::json;

fn said(amount: f64, currency: &str) -> Cost {
    Cost { amount, currency: currency.to_string() }
}

#[test]
fn dollars_of_accepts_usd_in_any_case_and_empty_currency_and_refuses_other_currencies() {
    assert_eq!(dollars_of(&said(0.42, "USD")), Some(0.42));
    assert_eq!(dollars_of(&said(0.42, "usd")), Some(0.42));
    assert_eq!(dollars_of(&said(0.42, " Usd ")), Some(0.42));
    assert_eq!(dollars_of(&said(0.42, "")), Some(0.42));
    assert_eq!(dollars_of(&said(0.42, "   ")), Some(0.42));

    for other in ["CNY", "cny", "EUR", "eur", "GBP", "JPY", "CAD"] {
        assert_eq!(dollars_of(&said(0.42, other)), None, "{other} must not count as US dollars");
    }

    for invalid in [0.0, -0.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(dollars_of(&said(invalid, "USD")), None, "{invalid} is not a positive dollar amount");
        assert_eq!(dollars_of(&said(invalid, "")), None, "{invalid} with empty currency is not a positive dollar amount");
    }
}

#[test]
fn family_sum_shares_the_same_currency_rule_including_empty_currency_and_refusing_cny() {
    let cost = crate::family::cost_under(
        &[1],
        &[(1, None), (2, Some(1)), (3, Some(1)), (4, Some(1))],
        |pane| match pane {
            1 => Some(("lead".into(), Some(said(0.40, "USD")))),
            2 => Some(("dsh-a".into(), Some(said(0.25, "")))),
            3 => Some(("dsh-b".into(), Some(said(2.50, "CNY")))),
            4 => Some(("euro".into(), Some(said(1.10, "EUR")))),
            _ => None,
        },
    );
    assert_eq!(
        cost.words().as_deref(),
        Some("at least $0.65"),
        "USD and empty currency add up ($0.40 + $0.25); CNY and EUR are treated as not told"
    );
}

#[test]
fn acp_usage_report_fallback_does_not_turn_cny_or_eur_into_usd() {
    let cny = crate::testkit::acp::usage_of(&json!({
        "input_tokens": 1200,
        "output_tokens": 300,
        "cost": { "amount": 2.50, "currency": "CNY" }
    }));
    assert_eq!(
        cny,
        Some(crate::chat::Event::Usage { used: 1500, size: 0, cost: None }),
        "a non-USD cost on a UsageReport update must not be rewritten to USD"
    );

    let usd = crate::testkit::acp::usage_of(&json!({
        "input_tokens": 1200,
        "output_tokens": 300,
        "cost": { "amount": 0.42, "currency": "usd" }
    }));
    assert_eq!(
        usd,
        Some(crate::chat::Event::Usage {
            used: 1500,
            size: 0,
            cost: Some(Cost { amount: 0.42, currency: "USD".into() }),
        })
    );
}

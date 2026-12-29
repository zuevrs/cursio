//! The currency that an agent names for what a session cost is kept to eight letters (`wire::usage_of`) and shown after the amount in the chip
//! of the Thread (`1.50 CAD` where its sign is not known): the cut is where a whole cluster ends, as every other cut of an agent's text is, so a
//! family of emoji, a flag or a letter with its accents at the eighth letter is not torn in two.

use super::*;
use crate::testkit::hostile;

/// What `usage_of` makes of a usage update that has `fields` besides the two counts it needs: the cost it made, when it made one.
fn cost_in(fields: &Value) -> Option<chat::Cost> {
    let mut update = json!({"sessionUpdate": "usage_update", "used": 1_000, "size": 200_000});
    update.as_object_mut().expect("an object").extend(fields.as_object().expect("fields").clone());
    match crate::acp::usage_of(&update) {
        Some(chat::Event::Usage { cost, .. }) => cost,
        other => panic!("a usage update made {other:?}"),
    }
}

/// The two ways of naming a currency: `amount` with its `currency` (a standard `usage_update`), and the `total` of omp's reports.
fn said_in(currency: &str) -> [Value; 2] {
    [json!({"cost": {"amount": 0.31, "currency": currency}}), json!({"cost": {"total": 0.31, "currency": currency}})]
}

fn dollars(currency: &str) -> Option<chat::Cost> {
    Some(chat::Cost { amount: 0.31, currency: currency.to_string() })
}

/// The currencies that are said every day are what the agent said, a blank around one is not part of it, and where a way of saying it has a
/// default (`total`, a bare number, the fields of the older reports), a currency that is missing, empty or only blanks is dollars; `amount` has
/// no default, and without a currency says no cost.
#[test]
fn the_usual_currencies_and_the_missing_one_read_as_they_did() {
    for currency in ["USD", "EUR", "RUB", "JPY", "CAD", "usd", "EIGHT-LT"] {
        for update in said_in(currency) {
            assert_eq!(cost_in(&update), dollars(currency), "{currency} in {update}");
        }
        for update in said_in(&format!("  {currency}\t")) {
            assert_eq!(cost_in(&update), dollars(currency), "{currency} with blanks around it, in {update}");
        }
    }
    let defaults = [
        json!({"cost": {"total": 0.31}}),
        json!({"cost": {"total": 0.31, "currency": ""}}),
        json!({"cost": {"total": 0.31, "currency": " \t "}}),
        json!({"cost": 0.31}),
        json!({"costUsd": 0.31}),
        json!({"cost_usd": 0.31}),
        json!({"totalCost": 0.31}),
    ];
    for update in defaults {
        assert_eq!(cost_in(&update), dollars("USD"), "{update}: dollars where no currency is said");
    }
    for update in [json!({"cost": {"amount": 0.31}}), json!({"cost": {"amount": 0.31, "currency": ""}}), json!({"cost": {"amount": 0.31, "currency": "  "}})] {
        assert_eq!(cost_in(&update), None, "{update}: an amount with no currency is no cost");
    }
}

/// What is longer than eight letters is cut to eight, by letters and not by bytes: a currency written in Cyrillic is not cut at four.
#[test]
fn a_currency_is_cut_to_eight_letters_and_no_further() {
    let long = "y".repeat(60);
    let cases = [
        ("ABCDEFG", "ABCDEFG"),
        ("ABCDEFGH", "ABCDEFGH"),
        ("ABCDEFGHI", "ABCDEFGH"),
        (long.as_str(), "yyyyyyyy"),
        ("рублей", "рублей"),
        ("долларов США", "долларов"),
    ];
    for (said, kept) in cases {
        for update in said_in(said) {
            assert_eq!(cost_in(&update), dollars(kept), "{said} in {update}");
        }
    }
}

/// An agent says what it likes of its own currency, so the cut can fall inside a cluster: a family of emoji, a flag, a letter with its accents,
/// a key cap. It falls between whole clusters (a cluster that does not fit in eight letters is left out), and the chip shows what was kept.
#[test]
fn a_currency_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(8, "tail", |what, line, kept| {
        for update in said_in(line) {
            let made = cost_in(&update).unwrap_or_else(|| panic!("{what} at the cut: no cost was made"));
            assert_eq!(made.currency, kept, "{what} at the cut");
            assert_eq!(made.words(), Some(format!("0.31 {kept}")), "{what} at the cut, as the chip says it");
        }
    });
    // A letter with several marks after it: all of them go with it or none do, whether the count ends inside them or after them.
    let marks = "e\u{301}\u{302}\u{303}\u{304}";
    for (fill, kept) in [(7, "x".repeat(7)), (6, "x".repeat(6)), (3, format!("{}{marks}", "x".repeat(3)))] {
        let said = format!("{}{marks}tail", "x".repeat(fill));
        for update in said_in(&said) {
            assert_eq!(cost_in(&update), dollars(&kept), "{fill} letters, then a letter with four marks");
        }
    }
}

/// A currency whose first cluster is longer than eight letters leaves nothing after the cut, and nothing reads as dollars where none is said
/// (`rail::dollars_of`): the cost is left out, in either way of saying it, and is never taken for dollars. After a cluster that does fit, the
/// rest is what is cut.
#[test]
fn a_currency_that_leaves_nothing_after_the_cut_is_no_cost_and_never_dollars() {
    // A letter with nine marks after it is one cluster of ten letters.
    let one_cluster = format!("e{}", "\u{301}".repeat(9));
    for update in said_in(&one_cluster) {
        assert_eq!(cost_in(&update), None, "{update}");
    }
    let short_first = format!("e\u{301}{one_cluster}");
    for update in said_in(&short_first) {
        assert_eq!(cost_in(&update), dollars("e\u{301}"), "{update}");
    }
}

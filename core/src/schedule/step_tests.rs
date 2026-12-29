//! The step of a cron field is a number of up to ten digits (`*/15`), and the field is filled from its first value by adding the step until the value is past the
//! last. A step that is nearly as large as a `u32` takes the sum past what a `u32` holds: a build that checks stops there, and one that does not wraps to a small
//! number and goes on from it, so that `5/4294967295` was the minutes 0 to 5 of every hour, and not minute 5.

use super::*;
use crate::zone::{DAY, days_from_civil};

/// Where the step of a field goes, for each of the five fields and each way a step is begun (`from/`, `from-to/`, `*/`).
const FIELDS: [&str; 10] = [
    "5/STEP * * * *",
    "1-3/STEP * * * *",
    "*/STEP * * * *",
    "0 7/STEP * * *",
    "0 0 9/STEP * *",
    "0 0 */STEP * *",
    "0 0 1 3/STEP *",
    "0 0 1 */STEP *",
    "0 0 * * 3/STEP",
    "0 0 * * */STEP",
];

#[test]
fn a_step_larger_than_its_field_names_the_value_it_starts_at_whatever_the_step_is() {
    for line in FIELDS {
        // A step of a hundred is past every field, and no sum of it is large.
        let wanted = Spec::parse(&line.replace("STEP", "100")).unwrap_or_else(|error| panic!("{line}: {error}"));
        for step in ["60", "4294967236", "4294967237", "4294967240", "4294967290", "4294967295"] {
            let said = line.replace("STEP", step);
            assert_eq!(Spec::parse(&said), Ok(wanted.clone()), "{said}");
        }
    }
}

#[test]
fn a_huge_step_from_one_minute_is_that_minute_and_no_other() {
    assert_eq!(Spec::parse("5/4294967295 * * * *"), Spec::parse("5 * * * *"));
    let utc = Zone::utc();
    let nine = days_from_civil(2026, 10, 13) * DAY + 9 * 3600;
    let spec = Spec::parse("5/4294967295 * * * *").unwrap();
    assert_eq!(next_after(&spec, nine, &utc), Some(nine + 5 * 60), "the next minute 5 of an hour, and not the minute after this one");
    assert_eq!(next_after(&spec, nine + 5 * 60, &utc), Some(nine + 3600 + 5 * 60));
}

#[test]
fn a_step_that_is_too_large_to_be_one_or_is_none_is_still_refused() {
    for step in ["0", "4294967296", "99999999999", "-1", "+", ""] {
        let said = format!("*/{step} * * * *");
        let error = Spec::parse(&said).expect_err(&said);
        assert!(error.message.contains("not a step"), "{said}: {error}");
        assert_eq!(error.at, 2, "{said}");
    }
}

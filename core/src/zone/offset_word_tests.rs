//! An offset that is written as a word (`+03:00`, `UTC-5`) and has far more hours or minutes than a clock has is no zone: it is told so as
//! every other word that is not one, and counting its seconds is not what overflows.

use super::Zone;

#[test]
fn an_offset_with_more_hours_or_minutes_than_fit_in_a_count_of_seconds_is_no_zone() {
    for word in [
        "+99999999999999999",
        "-99999999999999999",
        "UTC+99999999999999999",
        "utc-99999999999999999",
        "+9223372036854775807",
        "+1:99999999999999999",
        "-0:9223372036854775807",
        "+99999999999999999:99999999999999999",
    ] {
        assert!(Zone::named(word).is_err(), "{word}");
    }
}

#[test]
fn an_offset_that_is_a_clock_is_a_zone_as_it_was() {
    for (word, seconds) in [("+05:30", 19_800), ("-12", -43_200), ("UTC+3", 10_800), ("+14:00", 50_400), ("-0930", -34_200)] {
        assert_eq!(Zone::named(word).unwrap().offset_at(0), seconds, "{word}");
    }
    for word in ["+15", "-15:00", "+3:60", "+3:-1"] {
        assert!(Zone::named(word).is_err(), "{word}");
    }
}

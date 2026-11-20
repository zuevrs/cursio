//! The hours, the minutes and the seconds of a rule that is written as POSIX text (`EST5EDT,M3.2.0/2:30,M11.1.0`) are the ones of a clock: a count that is
//! no time of a clock, or so long that counting its seconds overflows, is no part of a rule.

use super::Zone;

#[test]
fn a_rule_with_a_count_that_no_clock_has_is_no_zone_and_makes_no_overflow() {
    for rule in [
        "EST99999999999999999",
        "EST9223372036854775807",
        "EST5:99999999999999999",
        "EST5:30:99999999999999999",
        "<+03>-99999999999999999",
        "EST5EDT4,M3.2.0/99999999999999999,M11.1.0",
        "EST5EDT,M3.2.0,M11.1.0/2:99999999999999999",
        "EST5EDT,M3.2.0,M11.1.0/2:30:99999999999999999",
        "EST168",
        "EST5:60",
        "EST5:30:60",
        "EST5EDT,M3.2.0/168,M11.1.0",
        "EST5EDT,M3.2.0,M11.1.0/-168",
        "EST5EDT,M3.2.0,M11.1.0/2:60",
    ] {
        assert!(Zone::posix(rule).is_err(), "{rule}");
    }
}

#[test]
fn a_rule_with_the_counts_of_a_clock_is_a_zone_as_it_was() {
    for rule in [
        "EST5EDT,M3.2.0,M11.1.0",
        "<+1245>-12:45<+1345>,M9.5.0/2:45,M4.1.0/3:45",
        "<-02>2<-01>,M3.4.4/71,M10.5.0/0",
        "<+0330>-3:30:15",
        "EST5EDT,M3.2.0/167,M11.1.0/-167",
        "EST24",
        "EST-167:59:59",
        "EST0",
    ] {
        let zone = Zone::posix(rule).unwrap_or_else(|why| panic!("{rule}: {why}"));
        // Asked for an instant of a year with summer time in it, and of the year 1970, it answers and does not overflow.
        for at in [0, 1_700_000_000, 1_800_000_000] {
            let _ = zone.offset_at(at);
        }
    }
    assert_eq!(Zone::posix("<+1245>-12:45").unwrap().offset_at(0), 12 * 3600 + 45 * 60);
    assert_eq!(Zone::posix("EST5:30:15").unwrap().offset_at(0), -(5 * 3600 + 30 * 60 + 15));
    assert_eq!(Zone::posix("EST-167:59:59").unwrap().offset_at(0), 167 * 3600 + 59 * 60 + 59);
}

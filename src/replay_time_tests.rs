//! The times that the replay bar and its head say hold at their edges: a time that rounds up to the next minute or hour is said in it, the words of a unit follow the language, and the
//! largest time there is does not wrap round to the smallest.

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn the_clock_of_the_bar_rounds_to_a_second_and_a_time_that_rounds_up_to_a_minute_or_an_hour_is_said_in_it() {
    // (milliseconds, the clock).
    let table: [(u64, &str); 14] = [
        (0, "0:00"),
        (499, "0:00"),
        (500, "0:01"),
        (999, "0:01"),
        (59_499, "0:59"),
        (59_500, "1:00"),
        (65_000, "1:05"),
        (3_599_499, "59:59"),
        (3_599_500, "1:00:00"),
        (3_725_000, "1:02:05"),
        (86_399_500, "24:00:00"),
        (360_000_000, "100:00:00"),
        (u64::MAX - 500, "5124095576030:25:51"),
        (u64::MAX, "5124095576030:25:51"),
    ];
    for (ms, words) in table {
        assert_eq!(clock(ms), words, "{ms} ms");
    }
}

#[test]
fn the_head_says_how_long_ago_in_the_unit_that_the_time_rounds_to_and_in_the_words_of_the_language() {
    // (milliseconds, English, Russian).
    let table: [(u64, &str, &str); 15] = [
        (0, "0 s", "0 с"),
        (499, "0 s", "0 с"),
        (500, "1 s", "1 с"),
        (59_499, "59 s", "59 с"),
        (59_500, "1 min", "1 мин"),
        (89_499, "1 min", "1 мин"),
        (90_000, "2 min", "2 мин"),
        (3_569_499, "59 min", "59 мин"),
        (3_569_500, "1 h", "1 ч"),
        (3_900_000, "1 h 5 min", "1 ч 5 мин"),
        (7_200_000, "2 h", "2 ч"),
        (86_400_000, "24 h", "24 ч"),
        (90_000_000, "25 h", "25 ч"),
        (u64::MAX - 500, "5124095576030 h 26 min", "5124095576030 ч 26 мин"),
        (u64::MAX, "5124095576030 h 26 min", "5124095576030 ч 26 мин"),
    ];
    assert_eq!(i18n::lang(), Lang::En);
    for (ms, english, _) in table {
        assert_eq!(how_long(ms), english, "{ms} ms");
    }
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (ms, _, russian) in table {
        assert_eq!(how_long(ms), russian, "{ms} ms");
    }
}

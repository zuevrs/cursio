//! The day that a reset falls on is said in the language of the window: the rail draws `Part.at` beside words that are (`{percent}% left`), and the English day stood there in a Russian window.

use super::*;

/// 2026-03-27 12:00 UTC, a Friday.
const FRIDAY_NOON: i64 = 1_774_612_800;

#[test]
fn the_day_of_a_reset_is_said_in_the_language_of_the_window() {
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (ahead, english) in [(1, "Sat"), (2, "Sun"), (3, "Mon"), (4, "Tue"), (5, "Wed"), (6, "Thu"), (7, "Fri")] {
        let said = reset_clock(FRIDAY_NOON + ahead * 86_400, FRIDAY_NOON, 0);
        let (day, clock) = said.split_once(' ').expect("a reset on another day says the day");
        assert_eq!(day, tr!(english), "{english}: the day is the one the window's language has for it");
        assert_ne!(day, english, "{english}: the window speaks Russian here, so it is not left in English");
        assert_eq!(clock, "12:00");
    }
}

#[test]
fn a_reset_today_says_the_clock_alone_in_any_language() {
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    assert_eq!(reset_clock(FRIDAY_NOON + 3600, FRIDAY_NOON, 0), "13:00");
}

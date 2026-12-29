//! The dates of the lines of the Automations page in a window that speaks another language: the name of a month and the name of a day come from the table, so that a Russian window has no English letter in
//! either of them. The places that spelled a date of their own (the stamp of an instant, a moment of a list) were the ones that said `Wed 16 Dec` there. Which words the table gives is the table's.

use super::*;
use crate::i18n::{self, Lang};
use crate::zone::{DAY, Zone, days_from_civil};

fn english_left(said: &str) -> bool {
    said.chars().any(|c| c.is_ascii_alphabetic())
}

#[test]
fn every_month_of_a_moment_goes_through_the_words_of_the_language() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for month in 1..=12 {
        let wall = days_from_civil(2027, month, 6) * DAY + 9 * 3600;
        for (which, said) in [("this year", moment_words(wall, 2027)), ("another year", moment_words(wall, 2026))] {
            assert!(!english_left(&said), "{which}, month {month}: {said}");
        }
        assert!(!short_month(month).is_empty(), "month {month} has a name");
    }
    assert_eq!(short_month(0), "", "there is no month before the first");
    assert_eq!(short_month(13), "", "or after the twelfth");
}

#[test]
fn every_day_of_the_stamp_of_an_instant_goes_through_the_words_of_the_language() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let zone = Zone::named("+03:00").expect("an offset is a zone");
    // Seven days in a row ask for each of the seven names once.
    for day in 0..7 {
        let said = zone.show(days_from_civil(2026, 10, 12 + day) * DAY + 6 * 3600);
        let name = said.split(' ').next().unwrap_or_default();
        assert!(!name.is_empty() && !english_left(name), "the name of the day in {said}");
    }
}

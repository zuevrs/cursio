//! The date of a day in Russian words. A month that follows a number is in the genitive (`25 ноября`, not `25 ноябрь`) and the day comes first; the label of a day, the line between two
//! days and the stamp under a message say it in the same words, because they are one function. These tests read the real `i18n/ru.tsv`, so a month that a pass over the table left
//! in its nominative, or in the order of English, is found here.

use super::*;
use crate::i18n::Lang;

/// The twelve months as a number puts them: `25 января`, in the order of the year.
const GENITIVE: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];

/// The same months alone, which is how a month stands when no number is before it, and how a table that was not written for a date would say it.
const NOMINATIVE: [&str; 12] = ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"];

/// Seconds since 1970 at a time of the UTC clock.
fn utc_at(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> SystemTime {
    let secs = zone::days_from_civil(year, month, day) * zone::DAY + hour * 3600 + minute * 60;
    UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).expect("a day after 1970"))
}

fn utc(_: SystemTime) -> i64 {
    0
}

#[test]
fn a_month_after_a_day_is_in_the_genitive_and_the_day_comes_first() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let today = zone::days_from_civil(2026, 11, 28);
    for month in 1..=12_i64 {
        let ix = usize::try_from(month - 1).expect("a month");
        let said = date_words(zone::days_from_civil(2026, month, 25), today);
        assert_eq!(said.split(' ').collect::<Vec<_>>(), ["25", GENITIVE[ix]], "month {month} of this year: the day, then the month in the genitive");
        assert_ne!(GENITIVE[ix], NOMINATIVE[ix], "the two lists are two cases");
    }
}

#[test]
fn a_date_of_another_year_says_the_year_after_the_month_and_one_of_this_year_does_not() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let today = zone::days_from_civil(2026, 11, 28);
    assert_eq!(date_words(zone::days_from_civil(2025, 9, 23), today).split(' ').collect::<Vec<_>>(), ["23", "сентября", "2025"]);
    assert_eq!(date_words(zone::days_from_civil(2026, 1, 1), today).split(' ').collect::<Vec<_>>(), ["1", "января"], "the first day of this year has no year");
    assert_eq!(date_words(zone::days_from_civil(1969, 12, 31), today).split(' ').collect::<Vec<_>>(), ["31", "декабря", "1969"], "a clock that was never set still says a date");
}

#[test]
fn the_line_between_two_days_and_the_stamp_of_a_message_say_the_date_in_the_same_words() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let now = utc_at(2026, 11, 28, 9, 22);
    let said = utc_at(2026, 11, 25, 14, 53);
    let line = day_words(said, now, &utc);
    assert_eq!(line.split(' ').collect::<Vec<_>>(), ["25", "ноября"]);
    assert_eq!(clock_words(said, now, &utc), format!("{line}, 14:53"), "the stamp is the same words and the clock after a comma");
}

#[test]
fn the_time_of_a_message_says_vchera_for_the_day_before_today_and_the_date_for_an_older_one() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let now = utc_at(2026, 11, 28, 9, 22);
    assert_eq!(clock_words(utc_at(2026, 11, 27, 23, 40), now, &utc), "Вчера, 23:40", "the word that the line between two days has for it, and the clock");
    assert_eq!(clock_words(utc_at(2026, 11, 28, 8, 5), now, &utc), "08:05", "today is the clock alone in every language");
    assert_eq!(clock_words(utc_at(2026, 11, 26, 14, 53), now, &utc), "26 ноября, 14:53");
    assert_eq!(day_words(utc_at(2026, 11, 27, 23, 40), now, &utc), "Вчера", "one word for yesterday, here and in the line between two days");
}

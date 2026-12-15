//! The line that says how many more looks have a mistake: the count says its verb and its noun as the number does, in English and in
//! Russian. With Russian forced the test reads the real `i18n/ru.tsv`.

use super::schemes_heard::more_told;
use crate::i18n::{self, Lang};

#[test]
fn in_english_one_more_look_has_a_mistake_and_the_others_have() {
    assert_eq!(i18n::lang(), Lang::En);
    let table = [
        (1, "a; and 1 more look has a mistake"),
        (2, "a; and 2 more looks have a mistake"),
        (5, "a; and 5 more looks have a mistake"),
        (11, "a; and 11 more looks have a mistake"),
        (21, "a; and 21 more looks have a mistake"),
        (1000, "a; and 1,000 more looks have a mistake"),
    ];
    for (more, said) in table {
        assert_eq!(more_told("a".to_string(), more), said, "{more} more");
    }
}

#[test]
fn in_russian_the_count_takes_the_form_of_its_number() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // One, 21 and 101 take the first form, two to four (and 22, 102) the second, the teens, five and the rest the third.
    let table = [
        (1, "a; и ещё в 1 схеме ошибка"),
        (2, "a; и ещё в 2 схемах ошибка"),
        (4, "a; и ещё в 4 схемах ошибка"),
        (5, "a; и ещё в 5 схемах ошибка"),
        (11, "a; и ещё в 11 схемах ошибка"),
        (21, "a; и ещё в 21 схеме ошибка"),
        (22, "a; и ещё в 22 схемах ошибка"),
        (25, "a; и ещё в 25 схемах ошибка"),
        (101, "a; и ещё в 101 схеме ошибка"),
        (111, "a; и ещё в 111 схемах ошибка"),
        (1000, "a; и ещё в 1\u{a0}000 схемах ошибка"),
    ];
    for (more, said) in table {
        assert_eq!(more_told("a".to_string(), more), said, "{more} more");
    }
}

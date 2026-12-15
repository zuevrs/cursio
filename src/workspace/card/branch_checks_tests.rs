//! The line of the Branch view about the checks that all passed says how many of how many with the noun that goes with the number: one check is a check, and in Russian the words
//! after the colon do not change with the count.

use super::*;
use crate::gitops::{Check, CheckState, Checks, Mergeable};
use crate::i18n::{self, Lang};

/// A pull request that nothing but a conflict holds back, with `count` checks that all passed.
fn held_with(count: usize) -> Pr {
    let items = (0..count).map(|ix| Check { name: format!("job {ix}"), state: CheckState::Passed, workflow: None, url: None }).collect();
    Pr {
        number: 15,
        state: PrState::Open,
        url: "https://example.invalid/p/15".into(),
        title: "Rename parse to read".into(),
        draft: false,
        mergeable: Mergeable::Conflicting,
        review: None,
        head: "cursio/rename".into(),
        base: "main".into(),
        checks: Checks::of(items),
        head_sha: String::new(),
    }
}

#[test]
fn checks_that_all_passed_are_one_check_or_many_by_their_count() {
    assert_eq!(i18n::lang(), Lang::En);
    let table = [
        (1, "1 of 1 check passed"),
        (2, "2 of 2 checks passed"),
        (5, "5 of 5 checks passed"),
        (11, "11 of 11 checks passed"),
        (21, "21 of 21 checks passed"),
        (101, "101 of 101 checks passed"),
    ];
    for (count, words) in table {
        assert_eq!(checks_line(&held_with(count)).as_deref(), Some(words), "{count} checks");
    }
    assert_eq!(checks_line(&held_with(0)), None, "no check, nothing to say");
}

#[test]
fn in_russian_the_checks_that_all_passed_are_said_with_the_same_words_whatever_their_count() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for count in [1, 2, 5, 11, 21, 22, 101] {
        assert_eq!(checks_line(&held_with(count)), Some(format!("Пройдено проверок: {count} из {count}")), "{count} checks");
    }
}

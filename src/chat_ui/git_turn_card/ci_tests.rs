//! The words of the line of how checks ended (`b2073`, N18, `git_turn_card.rs`): what it says first, the rest in its quiet words for a pass and for a failure, and how
//! a failure of the one check there is reads.

use super::*;
use crate::chat::CiLine;

fn line(total: usize, failed: usize) -> CiLine {
    CiLine { root: "/w".into(), number: 37, sha: "8d5f74b".into(), total, failed, at: 0, hidden: false }
}

#[test]
fn a_pass_says_green_and_how_many_checks_there_were() {
    assert_eq!(ci_title(&line(14, 0)), "CI green");
    assert_eq!(ci_note(&line(14, 0)), "on #37 \u{b7} 14 checks \u{b7} at 8d5f74b");
    assert_eq!(ci_note(&line(1, 0)), "on #37 \u{b7} 1 check \u{b7} at 8d5f74b");
}

#[test]
fn a_failure_says_failing_and_how_many_of_how_many() {
    assert_eq!(ci_title(&line(14, 2)), "CI failing");
    assert_eq!(ci_note(&line(14, 2)), "on #37 \u{b7} 2 of 14 checks \u{b7} at 8d5f74b");
    assert_eq!(ci_note(&line(1, 1)), "on #37 \u{b7} 1 check \u{b7} at 8d5f74b", "of one check, `1 of 1 checks` is not said");
}

#[test]
fn a_failure_of_many_checks_takes_its_noun_by_the_whole_in_english_and_in_russian() {
    // (the whole, how many of them failed, what English says, what Russian says).
    let table = [
        (2, 1, "on #37 \u{b7} 1 of 2 checks \u{b7} at 8d5f74b", "для #37 \u{b7} 1 из 2 проверок \u{b7} на 8d5f74b"),
        (5, 2, "on #37 \u{b7} 2 of 5 checks \u{b7} at 8d5f74b", "для #37 \u{b7} 2 из 5 проверок \u{b7} на 8d5f74b"),
        (11, 1, "on #37 \u{b7} 1 of 11 checks \u{b7} at 8d5f74b", "для #37 \u{b7} 1 из 11 проверок \u{b7} на 8d5f74b"),
        (21, 1, "on #37 \u{b7} 1 of 21 checks \u{b7} at 8d5f74b", "для #37 \u{b7} 1 из 21 проверки \u{b7} на 8d5f74b"),
        (22, 3, "on #37 \u{b7} 3 of 22 checks \u{b7} at 8d5f74b", "для #37 \u{b7} 3 из 22 проверок \u{b7} на 8d5f74b"),
        (101, 1, "on #37 \u{b7} 1 of 101 checks \u{b7} at 8d5f74b", "для #37 \u{b7} 1 из 101 проверки \u{b7} на 8d5f74b"),
    ];
    for (total, failed, english, _) in table {
        assert_eq!(ci_note(&line(total, failed)), english, "{failed} of {total}");
    }
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (total, failed, _, russian) in table {
        assert_eq!(ci_note(&line(total, failed)), russian, "{failed} из {total}");
    }
}

//! Which findings of a Thread's reviews stand in a review of its project, and who is named as having found each: made from the cards and from what the person did with the findings, with no window.

use super::marks::{Marks, Rate};
use super::slot::standing_in;
use super::verdicts::{MOST_ANSWER_CHARS, TurnKey, Verdicts};

fn turn(n: u32) -> TurnKey {
    TurnKey { n, fp: u64::from(n) }
}

/// A Thread's cards: for each (turn, who, answer) one review that ended with that answer.
fn held(answers: &[(u32, &str, &str)]) -> Verdicts {
    let mut verdicts = Verdicts::default();
    for (n, who, answer) in answers {
        let id = verdicts.begin(turn(*n), who.to_lowercase(), who.to_string());
        verdicts.say(id, answer);
    }
    verdicts
}

#[test]
fn every_finding_that_names_a_file_and_a_line_stands_and_is_named_for_who_found_it() {
    let verdicts = held(&[(1, "Codex", "Looks fine overall.\n\nsrc/a.rs:3: one\nsrc/b.rs:4: two")]);
    let got = standing_in(&verdicts, &Marks::default(), "Claude Code");
    assert_eq!(
        got.iter().map(|one| (one.finding.path.as_str(), one.finding.line, one.who.as_str())).collect::<Vec<_>>(),
        vec![("src/a.rs", 3, "Codex"), ("src/b.rs", 4, "Codex")]
    );
    assert!(got.iter().all(|one| one.rate.is_none() && !one.sent));
}

#[test]
fn an_answer_that_names_no_line_stands_nothing_and_a_card_that_reads_or_failed_has_nothing_to_stand() {
    let mut verdicts = held(&[(1, "Codex", "I looked at everything and it is fine.")]);
    verdicts.begin(turn(1), "gemini".into(), "Gemini".into());
    let failed = verdicts.begin(turn(1), "pi".into(), "Pi".into());
    verdicts.fail(failed, "pi has no way that only reads");
    assert!(standing_in(&verdicts, &Marks::default(), "Claude Code").is_empty());
}

#[test]
fn a_finding_that_was_put_away_stands_no_more_and_a_later_review_of_the_turn_does_not_bring_it_back() {
    let verdicts = held(&[(1, "Codex", "src/a.rs:3: one\nsrc/b.rs:4: two")]);
    let mut marks = Marks::default();
    let first = standing_in(&verdicts, &marks, "Claude Code").remove(0);
    marks.rate(first.turn, first.finding.key(), Rate::Down);
    let left = standing_in(&verdicts, &marks, "Claude Code");
    assert_eq!(left.iter().map(|one| one.finding.path.as_str()).collect::<Vec<_>>(), vec!["src/b.rs"], "a thumb down put the first away");
    // The person asked again: the same finding in other spacing and case is the same finding, and another one is new.
    let again = held(&[(1, "Gemini", "src/a.rs:3:   ONE\nsrc/c.rs:9: three")]);
    let shown = standing_in(&again, &marks, "Claude Code");
    assert_eq!(shown.iter().map(|one| one.finding.path.as_str()).collect::<Vec<_>>(), vec!["src/c.rs"]);
    // The same words about another turn are another finding.
    let other = held(&[(2, "Gemini", "src/a.rs:3: one")]);
    assert_eq!(standing_in(&other, &marks, "Claude Code").len(), 1);
}

#[test]
fn a_thumb_up_and_the_agent_having_been_told_are_told_with_the_finding() {
    let verdicts = held(&[(1, "Codex", "src/a.rs:3: one")]);
    let mut marks = Marks::default();
    let one = standing_in(&verdicts, &marks, "Claude Code").remove(0);
    marks.rate(one.turn, one.finding.key(), Rate::Up);
    marks.sent(one.turn, one.finding.key());
    let now = standing_in(&verdicts, &marks, "Claude Code").remove(0);
    assert_eq!((now.rate, now.sent), (Some(Rate::Up), true));
}

#[test]
fn two_reviewers_that_found_the_same_thing_in_one_turn_show_it_once_under_the_first_and_two_turns_show_it_twice() {
    let verdicts = held(&[(1, "Codex", "src/a.rs:3: boom"), (1, "Gemini", "src/a.rs:3: Boom")]);
    let got = standing_in(&verdicts, &Marks::default(), "Claude Code");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].who, "Codex");
    let two_turns = held(&[(1, "Codex", "src/a.rs:3: boom"), (2, "Codex", "src/a.rs:3: boom")]);
    assert_eq!(standing_in(&two_turns, &Marks::default(), "Claude Code").len(), 2);
}

#[test]
fn an_answer_as_long_as_a_card_holds_gives_a_few_findings_and_not_the_whole_log() {
    let numbered: String = (1..=3_000).map(|n| format!("src/a.rs:{n}: word{n}\n")).collect();
    let repeated = "src/a.rs:1: x\n".repeat(5_000);
    assert!(numbered.len() > MOST_ANSWER_CHARS, "the answer is longer than a card holds");
    let verdicts = held(&[(1, "Codex", numbered.as_str()), (2, "Codex", repeated.as_str())]);
    let got = standing_in(&verdicts, &Marks::default(), "Claude Code");
    assert_eq!(got.len(), super::findings::MOST_FINDINGS + 1, "the most of one answer, and the one finding that the other repeats");
}

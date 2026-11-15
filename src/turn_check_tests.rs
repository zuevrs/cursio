//! The rules of the check of a turn that need no server and no process (`turn_check`): what an answer is, what several come to, the loop guard,
//! what a request carries, and the words of a hold.

use super::*;
use serde_json::json;

fn named(name: &str, verdict: Verdict, reason: &str) -> (String, Answer) {
    (name.to_string(), Answer { verdict, reason: reason.to_string() })
}

#[test]
fn an_answer_is_a_verdict_word_and_a_reason() {
    assert_eq!(answer_of(&json!({"verdict": "pass"}), 3), Answer::pass());
    assert_eq!(answer_of(&json!({"verdict": "hold", "reason": "the tests are red"}), 3), Answer { verdict: Verdict::Hold, reason: "the tests are red".into() });
    assert_eq!(answer_of(&json!({"verdict": "ask", "reason": "ten files changed"}), 3), Answer { verdict: Verdict::Ask, reason: "ten files changed".into() });
    assert_eq!(answer_of(&json!({"verdict": "hold"}), 3), Answer { verdict: Verdict::Hold, reason: String::new() }, "a hold with no reason is still a hold");
    assert_eq!(answer_of(&json!({"verdict": "pass", "reason": "all good"}), 3), Answer::pass(), "a pass may say why; the host keeps none of it and shows nothing for it");
}

#[test]
fn any_other_shape_is_a_pass_and_nothing_a_plugin_adds_does_anything() {
    for odd in [
        json!(null),
        json!(true),
        json!(7),
        json!("hold"),
        json!(["hold"]),
        json!({}),
        json!({"verdict": null}),
        json!({"verdict": 1}),
        json!({"verdict": ["hold"]}),
        json!({"verdict": "HOLD"}),
        json!({"verdict": "Hold"}),
        json!({"verdict": " hold"}),
        json!({"verdict": "allow"}),
        json!({"verdict": "release"}),
        json!({"verdict": "done"}),
        json!({"verdict": "approve"}),
        json!({"verdict": ""}),
        json!({"result": {"verdict": "hold"}}),
        json!({"allow": true, "answer": "yes", "start": "claude", "enable": "other", "done": true}),
    ] {
        assert_eq!(answer_of(&odd, 3), Answer::pass(), "{odd}");
    }
    // A key that the host does not know is not read: the hold stands as it was said, and what else came with it is nowhere.
    let with_more = answer_of(&json!({"verdict": "hold", "reason": "red", "allow": true, "answer": "yes", "done": true, "release": "other"}), 3);
    assert_eq!(with_more, Answer { verdict: Verdict::Hold, reason: "red".into() });
    // A reason that is not words is none, and a hold with it is a hold.
    assert_eq!(answer_of(&json!({"verdict": "hold", "reason": {"text": "red"}}), 3), Answer { verdict: Verdict::Hold, reason: String::new() });
    assert_eq!(answer_of(&json!({"verdict": "hold", "reason": 5}), 3).reason, "");
}

#[test]
fn an_answer_that_names_another_pane_is_not_about_this_turn() {
    assert_eq!(answer_of(&json!({"verdict": "hold", "pane": 9, "reason": "no"}), 3), Answer::pass(), "pane 9 is not pane 3");
    assert_eq!(answer_of(&json!({"verdict": "hold", "pane": "3", "reason": "no"}), 3), Answer::pass(), "a pane that is not a number is not pane 3");
    assert_eq!(answer_of(&json!({"verdict": "hold", "pane": 3, "reason": "yes"}), 3).verdict, Verdict::Hold, "its own pane is fine");
}

#[test]
fn a_reason_is_a_line_of_at_most_two_hundred_chars() {
    let long = "x".repeat(5_000);
    let answer = answer_of(&json!({"verdict": "hold", "reason": long}), 3);
    assert!(answer.reason.chars().count() <= REASON_MOST, "{} chars", answer.reason.chars().count());
    assert!(answer.reason.ends_with('\u{2026}'), "a cut is told by an ellipsis");
    let wild = answer_of(&json!({"verdict": "hold", "reason": "red\n\u{1b}[2J\tgreen\u{202e}  blue"}), 3);
    assert!(!wild.reason.contains(['\n', '\t', '\u{1b}', '\u{202e}']), "no control, no turning of the text: {:?}", wild.reason);
    assert!(!wild.reason.contains("  "), "a run of blanks is one: {:?}", wild.reason);
    // A reason of letters that each carry an accent is cut between letters and never between a letter and its accent: a letter and its accent are two
    // chars, so a cut at a cluster keeps an even number of them and ends on an accent. (The joiners of a family of emoji are among the chars that no text
    // of a plugin keeps, so a family is not the test of a cluster here.)
    let accented = "e\u{301}".repeat(300);
    let cut = reason_of(&accented);
    assert!(cut.chars().count() <= REASON_MOST, "{} chars", cut.chars().count());
    assert!(cut.ends_with('\u{2026}'), "a cut is told by an ellipsis");
    let kept = cut.trim_end_matches('\u{2026}');
    assert!(kept.chars().count().is_multiple_of(2) && kept.ends_with('\u{301}'), "a cut at a cluster keeps whole letters: {} chars kept", kept.chars().count());
    // A flag is two chars that are one cluster too.
    let flags = "\u{1f1f7}\u{1f1fa}".repeat(300);
    let kept = reason_of(&flags);
    let kept = kept.trim_end_matches('\u{2026}');
    assert!(kept.chars().count().is_multiple_of(2), "a flag is never cut in two: {} chars kept", kept.chars().count());
}

#[test]
fn the_strictest_answer_wins_and_nothing_takes_a_hold_back() {
    assert_eq!(strictest(&[]), Outcome::pass(), "no plugin asked, nothing held");
    assert_eq!(strictest(&[named("A", Verdict::Pass, "")]), Outcome::pass());
    assert_eq!(strictest(&[named("A", Verdict::Pass, ""), named("B", Verdict::Pass, "")]), Outcome::pass());
    let held = strictest(&[named("A", Verdict::Pass, ""), named("B", Verdict::Hold, "red")]);
    assert_eq!(held, Outcome { verdict: Verdict::Hold, plugin: "B".into(), reason: "red".into() }, "a hold over a pass, whoever speaks first");
    let held = strictest(&[named("A", Verdict::Hold, "red"), named("B", Verdict::Pass, "")]);
    assert_eq!(held.plugin, "A", "and a pass after it takes nothing back");
    let asked = strictest(&[named("A", Verdict::Pass, ""), named("B", Verdict::Ask, "big")]);
    assert_eq!((asked.verdict, asked.plugin.as_str()), (Verdict::Ask, "B"));
    let both = strictest(&[named("A", Verdict::Ask, "big"), named("B", Verdict::Hold, "red")]);
    assert_eq!((both.verdict, both.plugin.as_str()), (Verdict::Hold, "B"), "a hold is stricter than an ask: it has no button of its own");
    let first = strictest(&[named("A", Verdict::Hold, "one"), named("B", Verdict::Hold, "two")]);
    assert_eq!((first.plugin.as_str(), first.reason.as_str()), ("A", "one"), "of two that are as strict, the first");
}

#[test]
fn a_plugin_that_held_three_turn_ends_in_a_row_is_not_asked_for_the_fourth() {
    let mut strikes = Strikes::default();
    for turn in 1..=3 {
        assert!(strikes.asks(5), "turn end {turn} is asked");
        strikes.note(5, Verdict::Hold);
    }
    assert!(!strikes.asks(5), "from the fourth it is not asked: the turn ends");
    assert!(strikes.asks(6), "another pane is another count");
    // An ask is a hold for the guard too.
    let mut mixed = Strikes::default();
    mixed.note(1, Verdict::Ask);
    mixed.note(1, Verdict::Hold);
    mixed.note(1, Verdict::Ask);
    assert!(!mixed.asks(1));
    // Only a pass wipes the count.
    let mut passes = Strikes::default();
    passes.note(1, Verdict::Hold);
    passes.note(1, Verdict::Hold);
    passes.note(1, Verdict::Pass);
    passes.note(1, Verdict::Hold);
    passes.note(1, Verdict::Hold);
    assert!(passes.asks(1), "hold, hold, pass, hold, hold: never three in a row");
    passes.note(1, Verdict::Hold);
    assert!(!passes.asks(1));
    passes.forget();
    assert!(passes.asks(1) && passes.is_empty(), "a plugin that starts afresh is asked about every pane again");
}

#[test]
fn the_loop_guard_remembers_a_bounded_number_of_panes() {
    let mut strikes = Strikes::default();
    for pane in 0..2_000 {
        strikes.note(pane, Verdict::Hold);
    }
    assert!(strikes.len() <= 256, "{} panes kept", strikes.len());
    assert!(strikes.asks(0), "the oldest was let go");
    assert!(strikes.asks(1_999), "one hold is not three");
}

#[test]
fn a_request_carries_bounded_words_and_files() {
    let files: Vec<String> = (0..500).map(|n| format!("src/f{n}.rs")).collect();
    let long = "w".repeat(10_000);
    let params = params_of(4, 99, Some("  Claude Code "), Some("/work/app"), Some(&long), &files);
    assert_eq!((params.pane, params.ts, params.agent.as_str(), params.cwd.as_str()), (4, 99, "Claude Code", "/work/app"));
    assert_eq!(params.summary.chars().count(), SUMMARY_MOST, "the closing words are cut at 2,000 chars");
    assert_eq!(params.changed.len(), CHANGED_MOST, "200 files at most");
    assert_eq!(params.changed[0], "src/f0.rs");
    let bare = params_of(1, 2, None, None, None, &[]);
    assert!((bare.agent.as_str(), bare.cwd.as_str(), bare.summary.as_str(), bare.changed.len()) == ("", "", "", 0));
    let path = "p".repeat(5_000);
    assert_eq!(params_of(1, 2, None, None, None, &[path]).changed[0].chars().count(), 1_024, "a path is cut too");
    let json = serde_json::to_value(&params).unwrap();
    for key in ["pane", "ts", "agent", "cwd", "summary", "changed"] {
        assert!(json.get(key).is_some(), "the request says {key}: {json}");
    }
}

#[test]
fn the_words_of_a_hold_name_the_plugin_and_say_why() {
    assert_eq!(line("Demo", "the tests are red"), "Held by Demo: the tests are red");
    assert_eq!(line("Demo", ""), "Held by Demo", "no reason, no colon");
    assert_eq!(line("  ", "red"), "Held by a plugin: red", "a plugin with no name is a plugin");
    assert_eq!(line("Demo", "  red  "), "Held by Demo: red");
}

#[test]
fn the_verdict_words_are_the_wire_words() {
    assert_eq!([Verdict::Pass, Verdict::Hold, Verdict::Ask].map(Verdict::word), ["pass", "hold", "ask"]);
    assert!(!Verdict::Pass.holds() && Verdict::Hold.holds() && Verdict::Ask.holds());
    assert_eq!(ASK_WAIT, Duration::from_secs(2), "the turn ends at two seconds, not when the slowest plugin is done");
}

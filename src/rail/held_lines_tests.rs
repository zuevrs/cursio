//! What the pill of an answer on its way says (`Pending::words`) is at most `HELD_LINES` lines, whatever the words are made of (`fix159` t2, after b562).
//! It holds the label of an option or the why of a refusal, which a program wrote and which may hold line breaks; the pill's box is `line_clamp(2)`, and
//! gpui's `line_clamp(n)` counts only the lines that a wrap makes and never the `\n` lines, so forty lines of a refusal were a text of forty lines in a
//! capsule of 38 points. The same file pins the boxes of the card that were right already, which cut by `lines_of` (it counts the line breaks).

use super::*;
use crate::testkit::hostile;

fn pending(label: &str, stage: Stage) -> Pending {
    Pending { key: (Some("devbox".to_string()), 4), title: "Claude Code".into(), option: 0, label: label.into(), hold: 2.0, serial: 3, stage }
}

/// How many lines a text takes where each `\n` or `\r\n` ends one (a break at the very end begins none).
fn lines(text: &str) -> usize {
    text.lines().count()
}

fn forty() -> String {
    (1..=40).map(|at| format!("ssh said {at}")).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_refusal_of_forty_lines_is_said_in_the_lines_of_the_pill_and_begins_as_it_did() {
    // A lost acknowledgment does not establish refusal. Keep the error visible in all three cases.
    for (stage, prefix) in [(Stage::Failed(forty()), "Not sent to Claude Code on devbox"),
        (Stage::Kept(forty()), "Delivery to Claude Code on devbox unconfirmed. Will retry"),
        (Stage::Unconfirmed(forty()), "Delivery to Claude Code on devbox unconfirmed")] {
        for here in [true, false] {
            let words = pending("Yes", stage.clone()).words(here);
            assert!(lines(&words) <= HELD_LINES, "{here}: {} lines of at most {HELD_LINES}: {words:?}", lines(&words));
            assert!(words.starts_with(&format!("{prefix}: ssh said 1\nssh said 2")), "{here}: the words begin as they did: {words:?}");
        }
    }
}

#[test]
fn a_label_of_forty_lines_is_said_in_the_lines_of_the_pill_while_it_is_held_and_on_its_way() {
    for stage in [Stage::Held, Stage::Sending] {
        for here in [true, false] {
            let words = pending(&forty(), stage.clone()).words(here);
            assert!(lines(&words) <= HELD_LINES, "{stage:?} {here}: {} lines of at most {HELD_LINES}: {words:?}", lines(&words));
            assert!(words.starts_with("Sending \u{201c}ssh said 1\nssh said 2"), "{stage:?} {here}: the words begin as they did: {words:?}");
        }
    }
}

#[test]
fn what_is_short_is_said_whole_as_it_was() {
    let sent = |stage| pending("Yes", stage);
    assert_eq!(sent(Stage::Held).words(true), "Sending \u{201c}Yes\u{201d}");
    assert_eq!(sent(Stage::Sending).words(false), "Sending \u{201c}Yes\u{201d} to Claude Code on devbox\u{2026}");
    assert_eq!(sent(Stage::Failed("could not reach devbox".into())).words(true), "Not sent to Claude Code on devbox: could not reach devbox");
    assert_eq!(sent(Stage::Kept("devbox is off".into())).words(true), "Delivery to Claude Code on devbox unconfirmed. Will retry: devbox is off");
    let two = sent(Stage::Failed("first\nsecond".into())).words(true);
    assert_eq!(two, "Not sent to Claude Code on devbox: first\nsecond", "two lines are the two that the pill has");
}

#[test]
fn a_hostile_label_or_refusal_is_said_in_the_lines_of_the_pill() {
    hostile::each_cut(0, |text, _| {
        let said = [text.to_string(), format!("{text}\n{text}\n{text}\n{text}"), format!("{text}\r\n{text}\r\n{text}\r\n{text}"), "\n".repeat(30)];
        for said in said {
            for stage in [Stage::Failed(said.clone()), Stage::Kept(said.clone()), Stage::Held, Stage::Sending] {
                let words = pending(&said, stage).words(false);
                assert!(lines(&words) <= HELD_LINES, "{} lines of at most {HELD_LINES}: {words:?}", lines(&words));
            }
        }
    });
}

#[test]
fn the_boxes_of_the_card_that_cut_by_lines_of_their_own_count_the_line_breaks() {
    for most in [SAID_LINES, TASK_LINES, QUESTION_LINES] {
        assert_eq!(lines_of(&forty(), most), most, "forty lines are the {most} that the box has");
    }
    assert_eq!(lines_of("one", SAID_LINES), 1);
    assert_eq!(lines_of("one\ntwo", SAID_LINES), 2);
    assert_eq!(lines_of(&"\n".repeat(40), SAID_LINES), SAID_LINES, "forty blank lines are lines too, and the box's is the most");
}

#[test]
fn lost_acknowledgment_keeps_ssh_details_out_of_the_card() {
    let said = "client_loop: send disconnect: Broken pipe (private-route)";
    let reply = pending("private-answer", Stage::Unconfirmed(said.into()));
    assert!(reply.interrupted());
    for here in [true, false] {
        let words = reply.words(here);
        assert!(!words.contains("client_loop") && !words.contains("private-"));
        assert_eq!(words.contains("devbox"), !here);
        assert!(!words.is_empty() && lines(&words) <= HELD_LINES);
    }
    assert_eq!(reply.stage, Stage::Unconfirmed(said.into()));
    for stage in [Stage::Kept(said.into()), Stage::Failed(said.into()), Stage::Unconfirmed("Permission denied".into())] {
        assert!(!pending("Yes", stage).interrupted());
    }
}

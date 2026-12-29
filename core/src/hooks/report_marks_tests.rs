//! Whose report a report is, read from the cards (b4832). Claude Code's settings file is run by other agents too (Cursor Agent and Grok read it and hand the command `cursio hook claude` their own
//! report), and `told_by` found them by a line of its own for each: one test of a key for Cursor, one more for Grok, and a third for the next agent that does the same. Each card now says which keys
//! its report carries that no other's does (`VendorHooks::report_marks`), and `told_by` reads the cards, so a new agent of this kind is a line in its card and not a change here.

use super::*;
use crate::vendors::{VendorId, all};
use serde_json::json;

/// A report that has each of `marks` as text, and the keys of Claude Code's own report beside them (every agent that runs its command adds these).
fn report_with(marks: &[&str]) -> Value {
    let mut report = json!({"hook_event_name": "Stop", "session_id": "0b1c-22", "cwd": "/w/app", "transcript_path": "/w/t.jsonl"});
    for mark in marks {
        report[*mark] = json!("a value");
    }
    report
}

/// The cards that say their report has marks.
fn marked() -> Vec<(VendorId, &'static [&'static str])> {
    all().iter().filter_map(|&vendor| vendor.spec().hooks.map(|hooks| (vendor, hooks.report_marks()))).filter(|(_, marks)| !marks.is_empty()).collect()
}

#[test]
fn the_cards_of_the_agents_that_run_claude_codes_commands_carry_their_marks() {
    let keys: Vec<&str> = marked().iter().map(|(vendor, _)| vendor.spec().key).collect();
    assert_eq!(keys, ["cursor", "grok"], "Cursor Agent writes `cursor_version` into every report and Grok writes its keys in camel case: a card that is added to this list says why");
}

#[test]
fn a_report_that_has_the_marks_of_a_card_is_told_as_that_agent_when_the_command_of_claude_code_got_it() {
    for (vendor, marks) in marked() {
        let key = vendor.spec().key;
        let report = report_with(marks);
        assert_eq!(told_by("claude", Some(&report)), key, "{key}: a report with {marks:?}");
        // The agent's own command says the same, and no other agent's command is changed by a report that says it was another's.
        assert_eq!(told_by(key, Some(&report)), key);
        for other in ["codex", "gemini", "warp", "omp", "droid"] {
            assert_eq!(told_by(other, Some(&report)), other, "{key}: the command of {other} stays its own");
        }
    }
}

#[test]
fn a_report_that_lacks_a_mark_or_has_one_that_is_not_text_is_not_that_agents() {
    for (vendor, marks) in marked() {
        let key = vendor.spec().key;
        for left_out in 0..marks.len() {
            let some: Vec<&str> = marks.iter().enumerate().filter(|(at, _)| *at != left_out).map(|(_, mark)| *mark).collect();
            assert_eq!(told_by("claude", Some(&report_with(&some))), "claude", "{key}: without {}", marks[left_out]);
        }
        for odd in [json!(null), json!(7), json!(""), json!(["x"]), json!({"a": 1})] {
            let mut report = report_with(marks);
            report[marks[0]] = odd.clone();
            assert_eq!(told_by("claude", Some(&report)), "claude", "{key}: {} as {odd}", marks[0]);
        }
    }
}

#[test]
fn a_report_of_claude_code_itself_and_a_report_that_is_not_an_object_are_claude_codes() {
    let claude_code = report_with(&[]);
    assert_eq!(told_by("claude", Some(&claude_code)), "claude");
    assert_eq!(told_by("claude", None), "claude");
    for report in [json!([]), json!("cursor_version"), json!(null), json!(3)] {
        assert_eq!(told_by("claude", Some(&report)), "claude", "{report}");
    }
}

#[test]
fn the_marks_of_one_card_are_never_the_marks_of_another_nor_a_key_that_claude_code_writes() {
    let claude_writes = ["hook_event_name", "session_id", "cwd", "transcript_path", "permission_mode", "prompt", "tool_name", "tool_input", "tool_response", "stop_hook_active", "source"];
    let cards = marked();
    for (vendor, marks) in &cards {
        assert!(!marks.iter().all(|mark| claude_writes.contains(mark)), "{}: marks that Claude Code writes too tell nothing: {marks:?}", vendor.spec().key);
        for (other, others) in &cards {
            if vendor != other {
                assert!(!others.iter().all(|mark| marks.contains(mark)), "a report with the marks of {} is also {}'s", vendor.spec().key, other.spec().key);
            }
        }
    }
}

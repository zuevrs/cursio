//! What the agents really supply of the parts of their context, tried with the shapes they write and with what is wrong in them.
//!
//! omp writes the report of `/context` with each bar in brackets and the share of the window after it (`renderAsciiBar` of its `format.ts`); the first tests of the reader wrote a bar of glyphs and nothing
//! after it, which the reader took and omp's own report it did not. So the report is made here the way omp makes it, from a breakdown, with made-up numbers. The line that an extension of omp's says is
//! made from the same breakdown, in which the messages are what is left of the total after the other categories and never less than nothing (`getContextBreakdown` of omp's `session-stats.ts`), so
//! the categories can add up to a little more than the total. No agent runs here and no number is a person's.

use super::*;
use crate::chat::parts::figures::Shape;
use crate::chat::parts::{Scope, Source};
use serde_json::{Value, json};

/// A bar as omp draws it for `tokens` of `window`: twenty-four cells in brackets and the share of the window after them.
fn bar(tokens: u64, window: u64) -> String {
    let fraction = (tokens as f64 / window as f64).clamp(0.0, 1.0);
    let filled = (fraction * 24.0).round() as usize;
    format!("[{}{}] {}%", "\u{2588}".repeat(filled), "\u{2591}".repeat(24 - filled), (fraction * 100.0).round() as u64)
}

/// The text of `/context` as omp writes it: the header with the share of the window that is used, a line for each category that has tokens, the reserve and the free room.
fn report(window: u64, used: u64, categories: &[(&str, u64)], buffer: u64, free: u64) -> String {
    let share = (used as f64 / window as f64 * 100.0).round() as u64;
    let mut lines = vec![format!("Context window: {window} tokens ({share}% used)")];
    for (label, tokens) in categories.iter().filter(|(_, tokens)| *tokens > 0) {
        lines.push(format!("  {label:<16} {}  {tokens} tokens", bar(*tokens, window)));
    }
    for (label, tokens) in [("Auto-compact buf", buffer), ("Free", free)] {
        if tokens > 0 {
            lines.push(format!("  {label:<16} {}  {tokens} tokens", bar(tokens, window)));
        }
    }
    lines.join("\n")
}

/// A session that has run a few turns: the categories in the order omp lists them, with counts that add up to the 24,000 that are used.
const SPENT: [(&str, u64); 6] =
    [("System prompt", 3_000), ("System tools", 6_000), ("System context", 900), ("Instruction files", 100), ("Skills", 0), ("Messages", 14_000)];

/// What omp's estimate of everything but the messages is in a session whose provider counted less than that (the messages are none, and the lines add up to 21,000 of the 18,000 that are used).
const CUT: [(&str, u64); 4] = [("System prompt", 4_500), ("System tools", 15_000), ("System context", 1_000), ("Instruction files", 500)];

#[test]
fn the_report_as_omp_writes_it_is_read_with_its_bars_and_the_share_that_each_line_says() {
    let text = report(200_000, 24_000, &SPENT, 30_000, 146_000);
    assert!(text.contains("] 73%  146000 tokens"), "a bar is in brackets with its share after it, as omp writes it: {text}");
    let snapshot = omp::read(&text).expect("the report as omp writes it is read");
    assert_eq!((snapshot.source, snapshot.scope, snapshot.window, snapshot.free, snapshot.buffer), (Source::OmpContext, Scope::Window, Some(200_000), Some(146_000), Some(30_000)));
    let said: Vec<(&str, Option<u64>)> = snapshot.categories.iter().map(|category| (category.id.as_str(), category.tokens)).collect();
    assert_eq!(
        said,
        [("system_prompt", Some(3_000)), ("tools", Some(6_000)), ("x-system-context", Some(900)), ("rules", Some(100)), ("conversation", Some(14_000))],
        "a category of no tokens has no line, and the reserve and the free room are no categories"
    );
    let shape = Shape::of(&snapshot, None);
    assert_eq!((shape.total, shape.percent(), shape.conflict), (24_000, Some(12), false), "the lines make the share that the header says");
}

#[test]
fn the_colours_that_some_versions_give_the_bars_are_no_part_of_the_report() {
    let plain = report(200_000, 24_000, &SPENT, 30_000, 146_000);
    let painted = plain.replace('[', "[\u{1b}[1m\u{1b}[38;5;39m").replace(']', "\u{1b}[39m]");
    assert_ne!(painted, plain, "the bars are painted");
    assert!(omp::read(&painted).is_some(), "the escapes of a terminal are not words: {painted:?}");
    assert_eq!(omp::read(&painted), omp::read(&plain), "and the report is the same one");
}

#[test]
fn a_bar_with_no_brackets_or_no_share_is_still_a_bar() {
    let bare = "Context window: 200000 tokens (12% used)\n  System prompt    \u{2588}\u{2591}\u{2591}\u{2591}  3000 tokens\n  Messages         \u{2588}\u{2588}\u{2591} 6% 21000 tokens\n  Free             \u{2588}\u{2588}\u{2588}\u{2588}  176000 tokens";
    let snapshot = omp::read(bare).expect("read");
    assert_eq!(snapshot.categories.iter().map(|category| category.tokens).collect::<Vec<_>>(), [Some(3_000), Some(21_000)]);
    assert_eq!(snapshot.free, Some(176_000));
}

#[test]
fn a_line_with_words_or_other_numbers_between_the_label_and_the_count_is_no_line_of_the_report() {
    let good = report(200_000, 24_000, &SPENT, 30_000, 146_000);
    let base = omp::read(&good).expect("read");
    // `Skills` has no line in the good report, so each of these is the one line that it would have, and it is none.
    for (line, why) in [
        ("  Skills           [\u{2588}\u{2591}] 1% x  900 tokens", "a word in the bar"),
        ("  Skills           [\u{2588}\u{2591}] 1% 2%  900 tokens", "two shares"),
        ("  Skills           [\u{2588}\u{2591}] 1.5%  900 tokens", "a share that is a fraction"),
        ("  Skills           [\u{2588}\u{2591}] 99999%  900 tokens", "a share that is longer than a share is"),
        ("  Skills           [\u{2588}\u{2591}] 1%  9.5k tokens", "a count that is not whole"),
        ("  Skills           [\u{2588}\u{2591}] 1%  -900 tokens", "a count that is below nothing"),
        ("  Skills           [\u{2588}\u{2591}] 1%  tokens", "no count"),
        ("  Skills           [\u{2588}\u{2591}] 1%  900 tokens left", "words after the count"),
        ("  Skills           5 6 tokens", "numbers and no bar"),
        ("  Skills: 900 text tokens", "words that only begin with a label"),
    ] {
        assert_eq!(omp::read(&format!("{good}\n{line}")), Some(base.clone()), "{why}: {line}");
        assert!(omp::read(&format!("Context window: 200000 tokens (12% used)\n{line}")).is_none(), "a report of nothing but {why} is no report");
    }
}

#[test]
fn a_report_whose_messages_omp_cut_to_nothing_is_kept_and_the_shape_says_the_counts_disagree() {
    // omp's total here is what the provider counted, 18,000; its own estimate of the rest is 21,000, so the messages are none and the lines are over the total, as `/context` prints them.
    let text = report(200_000, 18_000, &CUT, 30_000, 152_000);
    let snapshot = omp::read(&text).expect("lines that are a little over the total they came with are kept");
    let shape = Shape::of(&snapshot, None);
    assert_eq!(shape.total, 21_000, "what the lines add up to");
    assert!(shape.conflict, "and two counts that disagree say so");
}

/// The text that an extension of omp's writes for a breakdown, with the session and the model of these tests.
fn line(used: u64, categories: &[(&str, u64)], buffer: u64, free: u64) -> String {
    json!({
        "v": 1, "session": "S1", "model": "anthropic/claude-sonnet-4-5", "generation": 3, "contextWindow": 200_000,
        "usedTokens": used, "freeTokens": free, "autoCompactBufferTokens": buffer,
        "categories": categories.iter().map(|(id, tokens)| json!({"id": id, "tokens": tokens})).collect::<Vec<_>>(),
    })
    .to_string()
}

#[test]
fn a_line_whose_messages_omp_cut_to_nothing_is_a_reading_and_the_shape_says_the_counts_disagree() {
    // The same breakdown as the report above, said by the extension: 21,000 in four categories under a total of 18,000. It was dropped when the allowance was a twentieth of the total.
    let rest = [("systemPrompt", 4_500), ("systemTools", 15_000), ("systemContext", 1_000), ("instructionFiles", 500)];
    let reading = omp_status::read(&line(18_000, &rest, 30_000, 152_000)).expect("a reading");
    assert_eq!((reading.parts.total, reading.parts.categories.len()), (Some(18_000), 4));
    let shape = Shape::of(&reading.parts, None);
    assert_eq!((shape.total, shape.said, shape.conflict), (21_000, Some(18_000), true), "the total of the source stays as it said it, and the disagreement is said");
}

#[test]
fn categories_over_the_total_are_kept_up_to_a_twentieth_of_the_window_and_no_further() {
    let over = |by: u64| omp_status::read(&line(18_000, &[("systemPrompt", 4_000), ("systemTools", 14_000 + by)], 30_000, 152_000));
    assert!(over(0).is_some(), "categories that add up to the total");
    assert!(over(10_000).is_some(), "ten thousand over, which is a twentieth of the window of 200,000");
    assert!(over(10_001).is_none(), "one more is not one reading: two counts that are far apart");
    // What the report of `/context` does with the same lines, for the two ways omp says them are the one breakdown: a little over is read, and far over is not.
    let cut = |by: u64| omp::read(&report(200_000, 18_000, &[("System prompt", 4_000), ("System tools", 14_000 + by)], 30_000, 152_000));
    assert!(cut(5_000).is_some(), "five thousand over");
    assert!(cut(30_000).is_none(), "thirty thousand over");
}

#[test]
fn a_record_that_lacks_what_the_form_needs_or_says_it_in_the_wrong_shape_is_no_reading() {
    let whole: Value = serde_json::from_str(&line(24_000, &[("systemPrompt", 3_000), ("messages", 21_000)], 30_000, 146_000)).expect("JSON");
    assert!(omp_status::read(&whole.to_string()).is_some(), "the line that the others are made from is a reading");
    for field in ["v", "session", "model", "generation", "contextWindow", "categories"] {
        let mut made = whole.clone();
        made.as_object_mut().expect("an object").remove(field);
        assert!(omp_status::read(&made.to_string()).is_none(), "a line with no {field}");
    }
    for (path, bad) in [
        ("/categories", json!({"id": "messages", "tokens": 1})),
        ("/categories", json!(null)),
        ("/categories/0", json!("systemPrompt")),
        ("/categories/0", json!({"id": "systemPrompt"})),
        ("/categories/0", json!({"tokens": 3000})),
        ("/categories/0/id", json!(7)),
        ("/session", json!(5)),
        ("/model", json!(null)),
        ("/contextWindow", json!(null)),
        ("/usedTokens", json!([24000])),
        ("/usedTokens", json!(100_000_001u64)),
    ] {
        let mut made = whole.clone();
        *made.pointer_mut(path).expect(path) = bad.clone();
        assert!(omp_status::read(&made.to_string()).is_none(), "{path} = {bad}");
    }
    for text in ["[]", "null", "42", "\"{}\"", "{}", "{\"v\":1}", " "] {
        assert!(omp_status::read(text).is_none(), "{text:?} is no line");
    }
}

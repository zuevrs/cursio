//! The time that each row of a preview carries (b570): where each of the four agents that keep a session file writes the time of a line, what is
//! read of it, and what is left (a time that does not read, one that is not after 1970, an agent that has none). A row with no time says none:
//! the Thread shows no time under it, and never the moment that the file was read.

use super::*;
use serde_json::json;

/// 2026-03-01 10:00:00.250 UTC, which is this many milliseconds after 1970 once the fraction is let go (the Thread shows minutes).
const AT: &str = "2026-03-01T10:00:00.250Z";
const AT_MS: u64 = 1_772_359_200_000;

fn rows(product: Product, line: &serde_json::Value) -> Vec<PreviewRow> {
    rows_in(product, line.to_string().as_bytes(), true)
}

#[test]
fn a_line_of_claude_or_codex_carries_the_time_that_its_own_timestamp_says() {
    let claude = rows(Product::Claude, &json!({"type": "user", "timestamp": AT, "message": {"role": "user", "content": "q"}}));
    assert_eq!(claude.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(AT_MS)]);
    let codex = rows(
        Product::Codex,
        &json!({"type": "response_item", "timestamp": AT, "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "a"}]}}),
    );
    assert_eq!(codex.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(AT_MS)]);
}

#[test]
fn omp_and_pi_take_the_time_of_the_message_in_milliseconds_and_the_time_of_the_line_where_it_has_none() {
    for product in [Product::Omp, Product::Pi] {
        let own = rows(
            product,
            &json!({"type": "message", "timestamp": AT, "message": {"role": "user", "content": [{"type": "text", "text": "q"}], "timestamp": 1_772_359_260_000_u64}}),
        );
        assert_eq!(own.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(1_772_359_260_000)], "{}: the message's own time is the more exact", product.key());
        let line_only = rows(product, &json!({"type": "message", "timestamp": AT, "message": {"role": "user", "content": [{"type": "text", "text": "q"}]}}));
        assert_eq!(line_only.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(AT_MS)], "{}", product.key());
    }
}

#[test]
fn a_line_with_no_time_that_reads_has_none_and_is_still_a_row() {
    for (name, value) in [
        ("none", json!(null)),
        ("words", json!("yesterday at noon")),
        ("a number where a text is", json!(1_772_359_200)),
        ("before 1970", json!("1969-12-31T23:59:59Z")),
        ("the very start", json!("1970-01-01T00:00:00Z")),
    ] {
        let mut line = json!({"type": "user", "message": {"role": "user", "content": "q"}});
        if !value.is_null() {
            line["timestamp"] = value;
        }
        let said = rows(Product::Claude, &line);
        assert_eq!(said.len(), 1, "{name}: the words are a row all the same");
        assert_eq!(said[0].at, None, "{name}: and no time is made up for it");
    }
}

#[test]
fn the_parts_of_one_answer_have_the_time_of_the_line_they_are_in() {
    let said = rows(
        Product::Claude,
        &json!({"type": "assistant", "timestamp": AT, "message": {"role": "assistant", "content": [
            {"type": "text", "text": "first"}, {"type": "tool_use", "id": "t", "name": "Read", "input": {}}, {"type": "text", "text": "second"}]}}),
    );
    assert_eq!(said.iter().map(|row| (row.text.as_str(), row.at)).collect::<Vec<_>>(), [("first", Some(AT_MS)), ("second", Some(AT_MS))]);
}

#[test]
fn a_row_that_is_cut_for_its_length_keeps_its_time() {
    let long = "word ".repeat(2_000);
    let kept = last_of(rows(Product::Claude, &json!({"type": "user", "timestamp": AT, "message": {"role": "user", "content": long}})), 1);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].text.ends_with('\u{2026}'), "it was cut");
    assert_eq!(kept[0].at, Some(AT_MS), "the cut leaves the time as it was");
}

#[test]
fn an_agent_whose_file_is_not_read_has_no_time_to_give() {
    for product in [Product::Cursor, Product::OpenCode, Product::Gemini, Product::Dsh] {
        assert_eq!(said_at(product, &json!({"timestamp": AT})), None, "{}", product.key());
    }
}

#[test]
fn a_time_that_a_record_writes_in_text_is_read_in_milliseconds_and_one_that_does_not_read_is_none() {
    // The cards that read a file themselves (Droid, Antigravity) take the time of a line from its text: the fraction is let go of (the Thread shows minutes) and an offset counts.
    assert_eq!(millis_of(AT), Some(AT_MS));
    assert_eq!(millis_of("2026-03-01T12:00:00+02:00"), Some(AT_MS));
    // No time, a text that is none, and a time that is not after 1970 say nothing: a row never takes the moment that the file was read.
    for odd in ["", "yesterday", "1970-01-01T00:00:00Z", "1969-12-31T23:59:59Z", "2026-13-01T00:00:00Z"] {
        assert_eq!(millis_of(odd), None, "{odd:?}");
    }
}

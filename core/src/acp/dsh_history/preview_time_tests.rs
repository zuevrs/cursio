//! The preview that a Thread of dsh shows while the agent starts tells when each message was said: dsh's log has the time of every record (`time`, milliseconds since 1970), and a message made from a record
//! carries it into its row (`rows_of`, `PreviewRow::at`). A record with no time that reads leaves the time of its row none, and the moment that the log was read is never put in its place.

use super::*;

/// One record of the log, with the time that dsh wrote it at when there is one (`time` is any JSON value, so that what is not a time can be tried).
fn record(kind: &str, seq: u32, time: Option<Value>, data: Value) -> String {
    let mut record = json!({ "type": kind, "seq": seq, "data": data });
    if let Some(time) = time {
        record["time"] = time;
    }
    format!("{record}\n")
}

fn header() -> String {
    "{\"type\":\"session\",\"version\":3,\"id\":\"s-1\",\"createdAt\":1,\"cwd\":\"/work/app\"}\n".to_string()
}

/// What a person typed, at `time`.
fn typed(seq: u32, time: Option<Value>, text: &str) -> String {
    record("user/message", seq, time, json!({ "id": format!("u{seq}"), "source": { "kind": "user" }, "content": [{ "type": "text", "text": text }] }))
}

/// What the agent answered under the message `id`, at `time`, as blocks.
fn answered(seq: u32, time: Option<Value>, id: &str, text: &str) -> String {
    record("assistant/message", seq, time, json!({ "message": { "id": id, "content": [{ "type": "text", "text": text }] } }))
}

/// The rows of the preview that the log makes: who said it, what, and when.
fn rows(lines: &[String]) -> Vec<(bool, String, Option<u64>)> {
    let history = parse_jsonl(&lines.concat(), MAX_REPLAY_MESSAGES).expect("a log");
    rows_of(&history, 10).into_iter().map(|row| (row.user, row.text, row.at)).collect()
}

#[test]
fn each_message_of_the_preview_carries_the_time_of_the_record_that_it_was_made_from() {
    let said = rows(&[
        header(),
        typed(1, Some(json!(1790110894100u64)), "first question"),
        answered(2, Some(json!(1790110899500u64)), "a2", "first answer"),
        typed(3, Some(json!(1790111000000u64)), "second question"),
        record("assistant/message", 4, Some(json!(1790111005000u64)), json!({ "message": { "id": "a4", "content": "second answer" } })),
    ]);
    assert_eq!(
        said,
        [
            (true, "first question".to_string(), Some(1790110894100)),
            (false, "first answer".to_string(), Some(1790110899500)),
            (true, "second question".to_string(), Some(1790111000000)),
            (false, "second answer".to_string(), Some(1790111005000)),
        ]
    );
}

#[test]
fn a_message_of_two_records_has_the_time_of_the_first_and_a_record_with_no_time_that_reads_leaves_none() {
    let said = rows(&[
        header(),
        typed(1, Some(json!(1790110894100u64)), "go"),
        // One message that dsh wrote in two records: one row, and it was begun at the first.
        answered(2, Some(json!(1790110895000u64)), "a2", "part one"),
        answered(3, Some(json!(1790110897000u64)), "a2", "part two"),
    ]);
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[1], (false, "part one\n\npart two".to_string(), Some(1790110895000)));
    // No time, a time that is zero, and what is no number of milliseconds: the row says none, and is still a row.
    for time in [None, Some(json!(0)), Some(json!("soon")), Some(json!(-5)), Some(json!(1.5)), Some(json!(null))] {
        let said = rows(&[header(), typed(1, time.clone(), "go"), answered(2, time.clone(), "a2", "done")]);
        assert_eq!(said, [(true, "go".to_string(), None), (false, "done".to_string(), None)], "time {time:?}");
    }
}

#[test]
fn the_time_goes_with_the_message_into_the_replay_and_no_other_update_has_one() {
    let history = parse_jsonl(
        &[
            header(),
            typed(1, Some(json!(1790110894100u64)), "go"),
            record("assistant/message", 2, Some(json!(1790110895000u64)), json!({ "message": { "id": "a2", "content": [{ "type": "thinking", "thinking": "hm" }] } })),
            answered(3, Some(json!(1790110896000u64)), "a3", "ok"),
        ]
        .concat(),
        MAX_REPLAY_MESSAGES,
    )
    .expect("a log");
    let times: Vec<(String, Option<u64>)> = history
        .updates
        .iter()
        .map(|update| (update["sessionUpdate"].as_str().unwrap_or_default().to_string(), update.get("time").and_then(Value::as_u64)))
        .collect();
    assert_eq!(
        times,
        [
            ("user_message_chunk".to_string(), Some(1790110894100)),
            ("agent_thought_chunk".to_string(), None),
            ("agent_message_chunk".to_string(), Some(1790110896000)),
        ]
    );
}

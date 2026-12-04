//! OpenCode 2's own wait before it asks its model's provider again (2.4.4, with the provider's address refused): each attempt that is to come is said in a `session_info_update` whose
//! `_meta["opencode/retry"]` has the attempt, the time of the next one and the error of the last (`{"type": "provider.transport", "message": "ECONNREFUSED: ..."}`), and `null` once that wait is
//! over. The request fails with the last error only when the attempts are used up, ten of them and about a minute and a half later, so that without these words those seconds are a silence.

use crate::acp::omp_rpc::RetryNotice;
use serde_json::Value;

/// The longest wait that is told, in seconds: a time further off is a clock that does not agree, and nobody is told to wait for it.
const LONGEST_SECS: i64 = 600;

/// How many characters of the error's words are kept: the window cuts them again for its tooltip.
const REASON_CHARS: usize = 300;

/// What the update says of a wait: `Some(Some(notice))` for an attempt that is to come (the number of attempts is not said, so `of` is 0), `Some(None)` for the end of the wait, `None` where the update says nothing of it
/// or says it in a way that is not read (an attempt that is not a number from 1). A time of the next attempt that is not read, or that is past, is a wait of no time, which the window says as one second.
pub(super) fn wait_of(update: &Value, now: i64) -> Option<Option<RetryNotice>> {
    let said = update.get("_meta")?.get("opencode/retry")?;
    if said.is_null() {
        return Some(None);
    }
    let attempt = said.get("attempt")?.as_u64().filter(|attempt| *attempt >= 1)?;
    let next = said.get("nextRetryAt").and_then(Value::as_str).and_then(crate::limits::rfc3339);
    let delay_ms = next.map_or(0, |next| (next - now).clamp(0, LONGEST_SECS) as u64 * 1000);
    let words = said.get("error").and_then(|error| error.get("message")).and_then(Value::as_str).unwrap_or_default();
    let one_line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(Some(RetryNotice { attempt, of: 0, delay_ms, reason: crate::graphemes::head(&one_line, REASON_CHARS).to_string() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The update of the real 2.4.4 (the second attempt; its session shortened).
    fn seen() -> Value {
        json!({"sessionUpdate": "session_info_update", "_meta": {"opencode/retry": {
            "attempt": 2, "nextRetryAt": "2026-12-04T13:14:21.193Z",
            "error": {"type": "provider.transport", "message": "ECONNREFUSED: Unable to connect. Is the computer able to access the url?"}
        }}})
    }

    fn at(time: &str) -> i64 {
        crate::limits::rfc3339(time).expect("a time")
    }

    #[test]
    fn the_attempt_that_is_to_come_is_told_with_the_seconds_to_it_and_the_reason_the_last_one_failed() {
        let notice = wait_of(&seen(), at("2026-12-04T13:14:17Z")).expect("a wait is said").expect("and it is a wait");
        assert_eq!((notice.attempt, notice.of, notice.delay_ms), (2, 0, 4000));
        assert_eq!(notice.reason, "ECONNREFUSED: Unable to connect. Is the computer able to access the url?");
        assert_eq!(notice.line(), "The provider did not answer. Trying again in 4 s (attempt 2).");
    }

    #[test]
    fn null_is_the_end_of_the_wait_and_an_update_with_no_word_of_it_says_nothing() {
        let over = json!({"sessionUpdate": "session_info_update", "_meta": {"opencode/retry": null}});
        assert_eq!(wait_of(&over, 0), Some(None));
        for other in [
            json!({"sessionUpdate": "session_info_update", "title": "A title"}),
            json!({"sessionUpdate": "session_info_update", "_meta": {"usage": {}}}),
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "hi"}}),
        ] {
            assert_eq!(wait_of(&other, 0), None, "{other}");
        }
    }

    #[test]
    fn a_wait_that_is_said_oddly_is_read_as_far_as_it_goes_and_never_guessed() {
        let with = |retry: Value| json!({"_meta": {"opencode/retry": retry}});
        // No attempt, or one that is not a number from 1: nothing is told.
        for odd in [json!({}), json!({"attempt": 0}), json!({"attempt": "2"}), json!({"attempt": -1}), json!([])] {
            assert_eq!(wait_of(&with(odd.clone()), 0), None, "{odd}");
        }
        // A time that is past, not read, or far off is a wait of no time, or the longest that is told.
        let delay = |next: Value| wait_of(&with(json!({"attempt": 3, "nextRetryAt": next})), at("2026-12-04T13:00:00Z")).unwrap().unwrap().delay_ms;
        assert_eq!(delay(json!("2020-01-01T00:00:00Z")), 0);
        assert_eq!(delay(json!("soon")), 0);
        assert_eq!(delay(json!(7)), 0);
        assert_eq!(delay(json!("2026-12-04T13:00:30Z")), 30_000);
        assert_eq!(delay(json!("2999-01-01T00:00:00Z")), 600_000);
        // The words of the error are one line and not longer than the window will use.
        let long = "x".repeat(2000);
        let said = wait_of(&with(json!({"attempt": 4, "error": {"message": format!("first\n\n  second {long}")}})), 0).unwrap().unwrap();
        assert!(said.reason.starts_with("first second x") && !said.reason.contains('\n') && said.reason.chars().count() == REASON_CHARS, "{:?}", said.reason);
    }
}

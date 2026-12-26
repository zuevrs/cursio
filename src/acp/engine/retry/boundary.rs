//! A dropped response can belong to a prompt already running remotely.
//! Reconnecting the transport does not authorize replaying its side effects.

pub(super) fn expired(text: &str) -> bool {
    says_any(text, &["token has expired", "token expired", "token_expired", "expired_token", "invalid_grant", "session has expired"])
}

pub(super) fn stream_drop(text: &str) -> bool {
    says_any(text, &[
        "stream disconnected before completion",
        "stream closed before response.completed",
        "connection lost after write",
        "connection reset after write",
        "disconnected after write",
        "disconnected before result",
        "connection closed before response",
        "response lost",
    ])
}

pub(super) fn says_any(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| has(text, phrase))
}

/// Whether `text` has `phrase` in it as a word or words of its own: where the phrase begins or ends with a letter, a digit or an
/// underscore, the character next to it is none of them. `500` is not `5000`, and `econnreset` is not `econnreset_handler`.
pub(super) fn has(text: &str, phrase: &str) -> bool {
    let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let (first, last) = match (phrase.chars().next(), phrase.chars().next_back()) {
        (Some(first), Some(last)) => (is_word(first), is_word(last)),
        _ => return false,
    };
    text.match_indices(phrase).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + phrase.len()..].chars().next();
        let glued_before = first && before.is_some_and(is_word);
        let glued_after = last && after.is_some_and(is_word);
        !(glued_before || glued_after)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_loss_and_expiry_are_distinct_from_connect_failure() {
        for line in [
            "stream disconnected before completion: socket hang up",
            "stream closed before response.completed",
            "session busy: connection reset after write",
            "fetch failed: disconnected before result",
            "503: response lost",
        ] {
            assert!(stream_drop(line));
            assert!(!expired(line));
        }
        for line in ["token expired: fetch failed", "invalid_grant", "token_expired"] {
            assert!(expired(line));
        }
        for line in ["fetch failed", "offline", "token_expired_handler", "upstream disconnected before completion"] {
            assert!(!expired(line));
            assert!(!stream_drop(line));
        }
    }
}

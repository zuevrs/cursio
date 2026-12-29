//! A dropped response can belong to a prompt already running remotely.
//! Reconnecting the transport does not authorize replaying its side effects.

/// The adapter accepts case and separator variants of the protocol enum.
/// A different tag describes failure to open the stream in the first place.
pub(super) fn disconnected(tag: &str) -> bool {
    tag.bytes().filter(|byte| !matches!(byte, b'_' | b'-'))
        .map(|byte| byte.to_ascii_lowercase()).eq(b"responsestreamdisconnected".iter().copied())
}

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
        "connection reset by peer after write",
        "econnreset after write",
        "socket hang up after write",
        "timed out waiting for response",
        "timed out waiting for a response",
    ])
}

/// Inspect each diagnostic separately. A short busy hint in one field
/// must not conceal a lost response in another. Never infer permission
/// to resend from a diagnostic whose tail we did not inspect.
pub(super) fn uncertain(line: &str, limit: usize) -> bool {
    if line.len() > limit {
        return true;
    }
    // Adapters can wrap a provider diagnostic across lines inside a JSON string.
    let mut diagnostic = String::with_capacity(line.len());
    for word in line.split_whitespace() {
        if !diagnostic.is_empty() {
            diagnostic.push(' ');
        }
        diagnostic.push_str(word);
    }
    diagnostic.make_ascii_lowercase();
    stream_drop(&diagnostic)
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
    fn only_a_broken_stream_implies_possible_delivery() {
        for tag in ["ResponseStreamDisconnected", "response-stream-disconnected", "response_stream_disconnected"] {
            assert!(disconnected(tag));
        }
        for tag in ["responseStreamConnectionFailed", "responseStreamDisconnectedLater", "responseStreamDisconnected\0"] {
            assert!(!disconnected(tag));
        }
    }

    #[test]
    fn bounded_diagnostics_fail_closed_even_at_a_multibyte_cut() {
        for line in ["Busy: ECONNRESET after write", "503: timed out waiting for a response",
            "socket hang up after write", "connection RESET by peer after write"] {
            assert!(uncertain(line, 128));
        }
        assert!(uncertain("busy: stream closed\r\n before\tresponse.completed", 128));
        assert!(!uncertain("upstream  disconnected before completion", 128));
        assert!(uncertain("busy 💡", 6));
        assert!(!uncertain("busy", 4));
        assert!(!uncertain("connection refused", 128));
    }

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

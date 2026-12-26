//! A failed refresh can carry a transport retry hint or an exhausted retry budget.
pub(crate) fn expired(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    let mut words = lower.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
    words.any(|word| matches!(word,
        "refresh_token_expired" | "refresh_token_reused" | "refresh_token_invalidated"
        | "invalid_grant" | "expired_token" | "token_expired" | "authentication_error"
    )) || [
        "access token has expired",
        "access token expired",
        "oauth token expired",
        "oauth token has expired",
        "refresh token has expired",
        "refresh token was revoked",
        "refresh token was already used",
        "please log out and sign in again",
    ].iter().any(|phrase| lower.contains(phrase))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_failures_take_priority_over_retry_hints() {
        for reason in ["refresh_token_reused", "OAuth token has expired", "invalid_grant", "refresh_token_invalidated"] {
            assert!(expired(&format!("503: {reason}, retries exhausted")));
        }
    }

    #[test]
    fn transient_errors_and_partial_codes_do_not_request_login() {
        for message in ["session expired", "refresh token timeout", "not_token_expired", "429 quota exhausted", "invalid_grant_type"] {
            assert!(!expired(message));
        }
    }
}

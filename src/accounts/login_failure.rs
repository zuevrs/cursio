//! A failed refresh can carry a transport retry hint or an exhausted retry budget.
pub(crate) fn expired(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    let mut words = lower.split(|ch: char| !ch.is_alphanumeric() && ch != '_');
    // A provider can refuse refresh after a change of identity without a
    // machine code. A retry alone, or a request to choose a login, is insufficient.
    let rejected_refresh = lower.contains("access token") && lower.contains("refresh")
        && (lower.contains("another account") || lower.contains("different account"))
        && lower.contains("sign in again");
    words.any(lower_code) || rejected_refresh || [
        "access token has expired",
        "access token expired",
        "oauth token expired",
        "oauth token has expired",
        "refresh token has expired",
        "refresh token was revoked",
        "refresh token was already used",
        "please log out and sign in again",
    ].iter().any(|phrase| lower.match_indices(phrase).any(|(start, _)| {
        let word = |ch: char| ch.is_alphanumeric() || ch == '_';
        !lower[..start].ends_with(word) && !lower[start + phrase.len()..].starts_with(word)
    }))
}

/// Adapter error fields carry a single code. Never scan arbitrary nested payloads.
pub(crate) fn expired_code(code: &str) -> bool {
    lower_code(&code.to_ascii_lowercase())
}

fn lower_code(code: &str) -> bool {
    matches!(code,
        "refresh_token_expired" | "refresh_token_reused" | "refresh_token_invalidated"
        | "invalid_grant" | "expired_token" | "token_expired" | "authentication_error"
    )
}

/// An adapter can name the authentication endpoint in a transport or quota error.
/// Explicit protocol challenges and terminal refresh failures take precedence.
pub(crate) fn incidental_auth(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    if expired(&lower) || lower.contains("unauthorized") || lower.contains("unauthenticated")
        || lower.contains("authentication required") || lower.contains("not authenticated")
    {
        return false;
    }
    transport(&lower) || super::is_rate_limit_error(&lower)
}

fn transport(lower: &str) -> bool {
    [
        "offline", "network unreachable", "network is unreachable", "connection refused",
        "connection reset", "timed out", "timeout", "fetch failed", "enotfound", "eai_again",
        "network is down", "network error", "dns lookup failed",
    ].iter().any(|reason| lower.contains(reason))
}

/// A retry budget belongs to the request. Check each mention separately
/// because the same error can also report an exhausted provider quota.
pub(super) fn quota_exhausted(lower: &str) -> bool {
    lower.match_indices("exhausted").any(|(start, word)| {
        let before = lower[..start].trim_end();
        let after = lower[start + word.len()..].trim_start();
        let retries = ["retries", "retry budget", "retry attempts"];
        let spent = retries.iter().any(|subject| {
            before.strip_suffix(" were").or_else(|| before.strip_suffix(" was")).unwrap_or(before).ends_with(subject)
                || after.strip_prefix("all ").unwrap_or(after).starts_with(subject)
        });
        !spent || !transport(lower)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refresh_for_a_displaced_identity_stops_retries() {
        let refusal = "Access token refresh refused after switching to a different account. Sign in again.";
        assert!(expired(refusal));
        assert!(!incidental_auth(&format!("HTTP 429: {refusal}")));
        assert!(!expired("Access token refresh timed out while opening a different account"));
        assert!(!expired("Sign in again with another account"));
    }

    #[test]
    fn a_failed_connection_does_not_spend_the_working_accounts_quota() {
        for failure in ["OAuth offline", "authentication failed: network is down", "OAuth DNS lookup failed"] {
            let spent = format!("{failure} (retry budget exhausted)");
            assert!(incidental_auth(&spent));
            assert!(!expired(&spent));
            assert!(!super::super::is_rate_limit_error(&spent));
            assert!(super::super::is_rate_limit_error(&format!("{spent}: HTTP 429")));
            assert!(super::super::is_rate_limit_error(&format!("resource_exhausted: {spent}")));
            assert!(super::super::is_rate_limit_error(&format!("{spent}: credits exhausted")));
            assert!(!incidental_auth(&format!("{spent}: invalid_grant")));
        }
    }

    #[test]
    fn refresh_failures_take_priority_over_retry_hints() {
        for reason in ["refresh_token_reused", "OAuth token has expired", "invalid_grant", "refresh_token_invalidated"] {
            assert!(expired(&format!("503: {reason}, retries exhausted")));
        }
    }

    #[test]
    fn only_a_complete_provider_code_can_override_a_retry() {
        for code in ["refresh_token_reused", "invalid_grant", "token_expired"] {
            assert!(expired_code(code));
            assert!(!expired_code(&format!("other_{code}")));
            assert!(!expired_code(&format!("see {code}")));
        }
    }

    #[test]
    fn transient_errors_and_partial_codes_do_not_request_login() {
        for message in ["session expired", "refresh token timeout", "not_token_expired", "429 quota exhausted", "invalid_grant_type"] {
            assert!(!expired(message));
        }
    }

    #[test]
    fn transport_and_quota_during_refresh_do_not_replace_a_terminal_reason() {
        for transient in ["OAuth connection refused", "authentication service timed out", "OAuth rate limit reached"] {
            assert!(incidental_auth(transient));
            assert!(!expired(transient));
            let denied = format!("{transient}: REFRESH_TOKEN_INVALIDATED");
            assert!(expired(&denied));
            assert!(!incidental_auth(&denied));
            assert!(!super::super::is_rate_limit_error(&denied));
        }
        assert!(expired_code("Refresh_Token_Reused"));
        assert!(!expired_code(" refresh_token_reused "));
        assert!(!incidental_auth("401 Unauthorized after timeout"));
    }

    #[test]
    fn terminal_refresh_diagnostics_require_whole_words() {
        for reason in ["refresh token was revoked", "refresh token was already used", "refresh token has expired"] {
            assert!(expired(&format!("429 quota exceeded ({reason})")));
            assert!(!expired(&format!("other_{reason}")));
            assert!(!expired(&format!("{reason}_hint")));
        }
        assert!(!expired("λinvalid_grant"));
    }
}

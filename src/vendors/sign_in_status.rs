//! What the words of an agent's own status command say about whether the person is signed in (`first_hour::Reads`). Only a command that ends with exit code 0
//! whether the person is signed in or not needs a reader here; an agent whose command ends 1 when nobody is signed in is read by its exit code.
//!
//! Each reader is narrow on purpose: it says yes or no only for words it knows, and nothing for any other, so that a wording of a newer version that it
//! does not know leaves the page saying that Cursio cannot see it, and never a wrong yes. Nothing is kept of what the program printed (it may name an account): the
//! caller reads the answer and lets the text go.

/// What `cursor-agent status` (alias `whoami`; the docs list it as "View authentication status", with `--format text|json`) says. It ends 0 whether the person
/// is signed in or not (the text of a real 2026.11.13 said `Not logged in` and ended 0), so its words decide:
/// - signed in: `✓ Logged in as NAME` (a line that begins with `Logged in`, after the tick), or in JSON `"isAuthenticated": true`;
/// - not: `Not logged in`, or `"isAuthenticated": false` (`{"status":"unauthenticated","isAuthenticated":false,...,"message":"Not logged in"}`);
/// - neither: `Logged in (unable to fetch user details)`, which a stale saved login printed on 2026.08.11 while every run failed with `Authentication required`.
pub(crate) fn cursor(text: &str) -> Option<bool> {
    let lower = tidy(text);
    let squeezed: String = lower.chars().filter(|ch| !ch.is_whitespace()).collect();
    if squeezed.contains("\"isauthenticated\":false") {
        return Some(false);
    }
    if squeezed.contains("\"isauthenticated\":true") {
        return Some(true);
    }
    let lines: Vec<&str> = lower.lines().map(strip_tick).collect();
    if lines.iter().any(|line| says_no(line) || line.contains("authentication required")) {
        return Some(false);
    }
    if lines.iter().any(|line| line.contains("unable to fetch user details")) {
        return None;
    }
    lines.iter().any(|line| line.starts_with("logged in")).then_some(true)
}

/// What `devin auth status` ("Check authentication status" in Devin's command reference) says. It ends 0 either way as well:
/// - signed in: `Logged in (via Devin)` (seen on 3000.14.30821), or `Status: logged in` after `Auth mode: SSO (issuer: ...)` for a company's single sign-on;
/// - not: `Not logged in`, or `Status: not logged in ()` followed by ``Run `devin auth login` to sign in.``;
/// - neither: anything else.
pub(crate) fn devin(text: &str) -> Option<bool> {
    let lower = tidy(text);
    let lines: Vec<&str> = lower.lines().map(strip_tick).collect();
    if lines.iter().any(|line| says_no(line)) {
        return Some(false);
    }
    lines.iter().any(|line| line.starts_with("logged in") || line.starts_with("status: logged in")).then_some(true)
}

/// The words of a line that say nobody is signed in.
fn says_no(line: &str) -> bool {
    ["not logged in", "not signed in", "logged out", "not authenticated", "unauthenticated"].iter().any(|words| line.contains(words))
}

/// A line without the tick or cross that some programs print before it.
fn strip_tick(line: &str) -> &str {
    line.trim().trim_start_matches(|ch: char| matches!(ch, '\u{2713}' | '\u{2714}' | '\u{2705}' | '\u{2717}' | '\u{2718}' | '\u{274c}' | '\u{2022}' | '*' | '-') || ch.is_whitespace())
}

/// The text in lower case, with no control character but the new line and no carriage return.
fn tidy(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_control() || *ch == '\n').collect::<String>().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_agent_status_is_read_by_its_words() {
        for (said, says) in [
            ("\u{2713} Logged in as you@example.com\n", Some(true)),
            ("Logged in as you@example.com", Some(true)),
            ("\n  \u{2713} Logged in\n", Some(true)),
            ("{\"status\":\"authenticated\",\"isAuthenticated\":true,\"hasAccessToken\":true,\"hasRefreshToken\":true}", Some(true)),
            ("{\n  \"isAuthenticated\": true\n}\n", Some(true)),
            ("Not logged in\n", Some(false)),
            ("not logged in", Some(false)),
            ("{\"status\":\"unauthenticated\",\"isAuthenticated\":false,\"hasAccessToken\":false,\"hasRefreshToken\":false,\"message\":\"Not logged in\"}", Some(false)),
            ("Error: Authentication required. Please run 'agent login' first, or set CURSOR_API_KEY environment variable.\n", Some(false)),
            // A saved login that no longer works: it says logged in and cannot fetch the user, so nothing is said.
            ("\u{2713} Login successful!\nLogged in (unable to fetch user details)\n", None),
            ("", None),
            ("   \n\n", None),
            ("Status OK\n", None),
            ("Account settings are available\n", None),
            ("Cursor Agent 2026.11.13\n", None),
        ] {
            assert_eq!(cursor(said), says, "{said:?}");
        }
    }

    #[test]
    fn devin_auth_status_is_read_by_its_words() {
        for (said, says) in [
            ("Logged in (via Devin)\n", Some(true)),
            ("logged in (via devin)", Some(true)),
            ("Auth mode: SSO (issuer: https://sso.example.com)\nStatus: logged in\nUser: jsmith\nSubject: 6f1c2a0e\nGroups: devin-users\n", Some(true)),
            ("Not logged in\n", Some(false)),
            ("Auth mode: SSO (issuer: https://sso.example.com)\nStatus: not logged in ()\nRun `devin auth login` to sign in.\n", Some(false)),
            ("", None),
            ("devin 3000.14.30821\n", None),
            ("Run `devin auth login` to sign in.\n", None),
        ] {
            assert_eq!(devin(said), says, "{said:?}");
        }
    }

    #[test]
    fn words_that_are_not_known_say_nothing_and_a_carriage_return_does_not_matter() {
        assert_eq!(cursor("Logged in as a@b.c\r\n"), Some(true));
        assert_eq!(devin("Not logged in\r\n"), Some(false));
        // An account that is named so does not make it a sign-in line: the line has to begin with the words.
        assert_eq!(cursor("Welcome back, was logged in yesterday"), None);
    }
}

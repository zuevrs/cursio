//! Whether a turn that failed may be sent again by itself, and after how long (`build53_retry_after_failure`, his growth point `g_retry`).
//!
//! This first part is only the DECISION, from the facts of the failed turn: it has no window in it, no clock and no switch (the part that
//! asks it and does what it says, `Engine::try_again`, is further down this file).
//!
//! The rule is the narrow one. A turn is sent again only when the SERVICE failed (it was overloaded, answered with a server error of its
//! own, or the connection dropped) AND the agent had said and done nothing in the turn yet, so that the same message once more cannot do
//! a thing twice. What this table does not know is not retried (`Why::Unknown`): a word is a row only where a test in the tree shows an
//! agent saying it (`Row::seen`, and `every_row_is_said_where_it_says_it` reads that file), and a failure that is a limit, a sign-in, a
//! lost session, a model that is gone, a refusal or a bad request is NEVER retried, also where a row would match it.

use super::*;
use crate::vendors::VendorId;

/// How many times one message is sent again after its first send failed. Whatever the failure, the message goes out at most this
/// many times more, and then today's error card stays.
pub(super) const TRIES: u32 = 3;

/// How long it waits before the first, the second and the third try: doubling from 8 s, a little under a minute in all.
pub(super) const WAITS: [Duration; TRIES as usize] = [Duration::from_secs(8), Duration::from_secs(16), Duration::from_secs(32)];

/// What is known of a turn that failed, when it failed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Facts<'a> {
    /// Which agent it is, where the engine knows (its card), for the words that one agent alone says.
    pub agent: Option<VendorId>,
    pub failure: &'a Failure,
    /// The agent said or did anything since this send: a word, a thought, a call of a tool, a plan, a question for the person.
    pub did_something: bool,
    /// The person asked to stop the turn.
    pub stopped: bool,
    /// How many times the message was sent again already (0 at the first failure).
    pub tried: u32,
}

/// What to do with a failed turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    /// Send it again after this long.
    Retry(Duration),
    /// Leave it as it ended, and say why not (for the tests and for whoever reads a trace).
    Never(Why),
}

/// Why a turn is not sent again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// The person stopped it.
    Stopped,
    /// The agent had said or done something in it: sending the message again could do it twice.
    Did,
    /// It was sent again as often as it is (`TRIES`).
    TriesUsed,
    /// The agent wants signing in, or the key it was given is not taken: a try with the same key is the same answer.
    SignedOut,
    /// A rate limit, a quota or a plan's limit: its lifting is its own business (a window says when).
    Limit,
    /// The session is held by another program, or the agent no longer has it.
    SessionLost,
    /// The model is not to be had.
    ModelGone,
    /// The agent declined, for what was asked.
    Refused,
    /// The request is what the agent did not take (invalid, too long): the same request is the same answer.
    BadRequest,
    /// No word of the table is in what it said, so it is not known to be the service's.
    Unknown,
}

impl Why {
    /// The word of it in a trace and in the tests.
    pub(super) fn slug(self) -> &'static str {
        match self {
            Why::Stopped => "stopped",
            Why::Did => "did",
            Why::TriesUsed => "tries-used",
            Why::SignedOut => "signed-out",
            Why::Limit => "limit",
            Why::SessionLost => "session-lost",
            Why::ModelGone => "model-gone",
            Why::Refused => "refused",
            Why::BadRequest => "bad-request",
            Why::Unknown => "unknown",
        }
    }
}

/// What a row of the table says the service did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// It answered that it cannot take the request now: overloaded, or a server error of its own.
    Server,
    /// The connection to it dropped, or it did not answer in time.
    Connection,
}

/// One thing that an agent says when the service failed, and that is worth asking again after.
#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    /// The agent that says it, or none for the words of the service or of the program under the agent, which every agent that
    /// speaks to it repeats (Anthropic's `overloaded_error`, Node's `ECONNRESET`).
    pub agent: Option<VendorId>,
    /// The words, in lower case, that are looked for in what it said, as a word or words of their own.
    pub words: &'static str,
    pub kind: Kind,
    /// A whole failure as the tree shows it said: `words` is in it, and it is retried.
    pub sample: &'static str,
    /// The file of the tree where a test has `sample` in it, which is the proof that an agent says it.
    pub seen: &'static str,
}

/// The table of what is said. A new row needs a `sample` that a test in the tree already has (or one the row's own commit adds).
pub(super) const ROWS: &[Row] = &[
    // The service says it is overloaded: Anthropic's own type of the failure, which Claude Code and omp pass on word for word.
    Row {
        agent: None,
        words: "overloaded_error",
        kind: Kind::Server,
        sample: "529 overloaded_error: Overloaded",
        seen: "src/acp/tests/omp_retry_line.rs",
    },
    // omp over ACP wraps the same failure as an internal error with its reason in the details.
    Row {
        agent: Some(VendorId::Omp),
        words: "the model is overloaded",
        kind: Kind::Server,
        sample: "the model is overloaded",
        seen: "src/acp/tests/dialects.rs",
    },
    // omp over RPC says that it is retryable in so many words, after the model and the status that it tells.
    Row {
        agent: Some(VendorId::Omp),
        words: ", retryable)",
        kind: Kind::Server,
        sample: "Overloaded (claude-sonnet-4-5, HTTP 529, retryable)",
        seen: "src/acp/omp_rpc.rs",
    },
    // The three statuses of a server that failed by itself, by their words.
    Row {
        agent: None,
        words: "internal server error",
        kind: Kind::Server,
        sample: "500 Internal Server Error",
        seen: "src/acp/tests/omp_retry_line.rs",
    },
    Row {
        agent: None,
        words: "bad gateway",
        kind: Kind::Server,
        sample: "HTTP 502 Bad Gateway: upstream server error",
        seen: "src/chat_states.rs",
    },
    Row {
        agent: None,
        words: "service unavailable",
        kind: Kind::Server,
        sample: "503 Service Unavailable",
        seen: "src/acp/tests/omp_retry_line.rs",
    },
    Row {
        agent: None,
        words: "upstream server error",
        kind: Kind::Server,
        sample: "HTTP 502 Bad Gateway: upstream server error",
        seen: "src/chat_states.rs",
    },
    // The connection dropped: Node's own words for it, which the agents that run on Node print as they are.
    Row {
        agent: None,
        words: "econnreset",
        kind: Kind::Connection,
        sample: "Connection reset by peer (ECONNRESET) [request_id: req_019abcxyz99]",
        seen: "src/chat_states.rs",
    },
    Row {
        agent: None,
        words: "connection reset by peer",
        kind: Kind::Connection,
        sample: "read ECONNRESET: connection reset by peer",
        seen: "src/chat_states.rs",
    },
    Row {
        agent: None,
        words: "socket hang up",
        kind: Kind::Connection,
        sample: "it failed: ECONNRESET: socket hang up",
        seen: "src/chat_states.rs",
    },
    Row { agent: None, words: "fetch failed", kind: Kind::Connection, sample: "fetch failed", seen: "src/chat_states.rs" },
    Row {
        agent: None,
        words: "request timed out",
        kind: Kind::Connection,
        sample: "Request timed out",
        seen: "src/acp/tests/omp_retry_line.rs",
    },
];

/// The most of a failure's words that is read: a failure is a line or two, and a hostile one is not read past this (what is past it
/// is not looked at, so a word there is not a row, and the failure is not retried).
const READ: usize = 4096;

impl Row {
    /// Whether this row is said in `text` (already in lower case and cut) by this agent.
    fn says(&self, agent: Option<VendorId>, text: &str) -> bool {
        (self.agent.is_none() || self.agent == agent) && has(text, self.words)
    }
}

/// Decides, from the facts of a turn that failed, whether it is sent again, and after how long.
pub(super) fn decide(facts: &Facts) -> Verdict {
    if facts.stopped {
        return Verdict::Never(Why::Stopped);
    }
    if facts.did_something {
        return Verdict::Never(Why::Did);
    }
    if facts.tried >= TRIES {
        return Verdict::Never(Why::TriesUsed);
    }
    let text = words_of(facts.failure);
    if let Some(why) = never(facts.failure, &text) {
        return Verdict::Never(why);
    }
    if ROWS.iter().any(|row| row.says(facts.agent, &text)) {
        return Verdict::Retry(WAITS[facts.tried as usize]);
    }
    Verdict::Never(Why::Unknown)
}

/// What a failure says that is never to be asked again, whatever else it says. It is looked for before the table is: a limit that
/// is worded with an `overloaded_error` in it is a limit.
fn never(failure: &Failure, text: &str) -> Option<Why> {
    if failure.wants_signing_in() || crate::vendors::is_signed_out_error(failure.code, failure.data.as_ref()) || says_any(text, SIGNED_OUT) {
        return Some(Why::SignedOut);
    }
    if crate::accounts::is_rate_limit_error(text) || says_any(text, LIMIT) {
        return Some(Why::Limit);
    }
    if says_any(text, HELD_SESSION_PHRASES) || says_any(text, SESSION_LOST) {
        return Some(Why::SessionLost);
    }
    if says_any(text, MODEL_GONE) {
        return Some(Why::ModelGone);
    }
    if says_any(text, REFUSED) {
        return Some(Why::Refused);
    }
    // The codes of JSON-RPC for a request that is not understood: the agent does not take THIS request, and it is the same one again.
    if matches!(failure.code, -32700 | -32600 | -32601 | -32602) || says_any(text, BAD_REQUEST) {
        return Some(Why::BadRequest);
    }
    None
}

const SIGNED_OUT: &[&str] = &[
    "not signed in",
    "not logged in",
    "/login",
    "invalid api key",
    "invalid x-api-key",
    "invalid_api_key",
    "incorrect api key",
    "authentication_error",
    "unauthorized",
    "forbidden",
    "permission_error",
    "token has expired",
    "401",
    "403",
];

const LIMIT: &[&str] = &["429", "quota", "limit", "credits", "billing"];

const SESSION_LOST: &[&str] = &[
    "no such session",
    "session not found",
    "session does not exist",
    "unknown session",
    "invalid session",
    "could not find session",
    "no conversation found",
    "session load",
];

const MODEL_GONE: &[&str] = &[
    "model_not_found",
    "not_found_error",
    "model not available",
    "model is not available",
    "model unavailable",
    "model is unavailable",
    "unknown model",
    "invalid model",
    "unsupported model",
    "model is not supported",
    "does not exist",
    "do not have access",
];

const REFUSED: &[&str] = &[
    "refusal",
    "refused to",
    "content policy",
    "content_policy",
    "content filter",
    "content_filter",
    "usage policy",
    "safety",
];

const BAD_REQUEST: &[&str] = &[
    "invalid_request_error",
    "invalid request",
    "bad request",
    "prompt is too long",
    "context length",
    "context window",
    "maximum context",
    "too many tokens",
    "request too large",
    "payload too large",
    "400",
    "413",
    "422",
];

/// What the failure says, in lower case and no longer than `READ` bytes for each part: its message and what the agent adds to it
/// (`Failure::said` gives the same words, whole; a failure can be as long as an agent likes, and this is only looked through).
fn words_of(failure: &Failure) -> String {
    let mut text = head(&failure.message, READ).to_ascii_lowercase();
    let more = failure.data.as_ref().and_then(|data| match data {
        Value::String(text) => Some(text.as_str()),
        other => other.get("details").or_else(|| other.get("message")).and_then(Value::as_str),
    });
    if let Some(more) = more.filter(|more| !more.is_empty()) {
        text.push(' ');
        text.push_str(&head(more, READ).to_ascii_lowercase());
    }
    text
}

/// The first `most` bytes of `text`, or fewer where that would cut a character in two. It is for text that is LOOKED THROUGH and is
/// never shown, which is why it is no grapheme cut (`graphemes`).
fn head(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn says_any(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| has(text, phrase))
}

/// Whether `text` has `phrase` in it as a word or words of its own: where the phrase begins or ends with a letter, a digit or an
/// underscore, the character next to it is none of them. `500` is not `5000`, and `econnreset` is not `econnreset_handler`.
fn has(text: &str, phrase: &str) -> bool {
    let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let (first, last) = match (phrase.chars().next(), phrase.chars().next_back()) {
        (Some(first), Some(last)) => (is_word(first), is_word(last)),
        _ => return false,
    };
    text.match_indices(phrase).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + phrase.len()..].chars().next();
        !(first && before.is_some_and(is_word)) && !(last && after.is_some_and(is_word))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(code: i64, message: &str, details: Option<&str>) -> Failure {
        Failure { code, message: message.to_string(), data: details.map(|details| json!({"details": details})) }
    }

    fn facts(failure: &Failure) -> Facts<'_> {
        Facts { agent: None, failure, did_something: false, stopped: false, tried: 0 }
    }

    fn verdict(message: &str) -> Verdict {
        decide(&facts(&failure(INTERNAL_ERROR, message, None)))
    }

    const EIGHT: Verdict = Verdict::Retry(Duration::from_secs(8));

    #[test]
    fn every_row_retries_the_sample_it_was_made_from() {
        for row in ROWS {
            assert!(row.sample.to_ascii_lowercase().contains(row.words), "the words {:?} are in their sample {:?}", row.words, row.sample);
            let said = failure(INTERNAL_ERROR, row.sample, None);
            let by = Facts { agent: row.agent, ..facts(&said) };
            assert_eq!(decide(&by), EIGHT, "{:?} said by {:?}", row.sample, row.agent);
            // Words that one agent says are not another agent's: for one that is not that agent they are no row.
            if let Some(agent) = row.agent {
                let other = if agent == VendorId::Claude { VendorId::Codex } else { VendorId::Claude };
                let unknown = Facts { agent: Some(other), ..facts(&said) };
                let alone = ROWS.iter().filter(|other_row| other_row.says(unknown.agent, &words_of(&said))).count();
                assert_eq!(decide(&unknown) == EIGHT, alone > 0, "{:?} is no word of {other:?} alone", row.sample);
            }
        }
    }

    #[test]
    fn every_row_is_said_where_it_says_it() {
        // A word is in the table only where the tree shows an agent say it: the sample is in the file that has the test.
        for row in ROWS {
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(row.seen);
            let source = std::fs::read_to_string(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
            assert!(source.contains(row.sample), "{:?} is not in {}", row.sample, row.seen);
        }
    }

    #[test]
    fn a_row_is_a_kind_of_failure_and_is_said_once_in_the_table() {
        let mut seen = std::collections::HashSet::new();
        for row in ROWS {
            assert!(seen.insert((row.agent, row.words)), "{:?} is a row twice", row.words);
            assert_eq!(row.words, row.words.to_ascii_lowercase(), "the words of a row are in lower case");
            assert!(!row.words.trim().is_empty());
        }
        assert!(ROWS.iter().any(|row| row.kind == Kind::Server) && ROWS.iter().any(|row| row.kind == Kind::Connection));
    }

    #[test]
    fn the_words_of_the_service_are_found_in_the_message_and_in_what_the_agent_adds() {
        // omp's trace: an internal error and the reason in its details (`Failure::said` joins them, as `words_of` does).
        let omp = failure(INTERNAL_ERROR, "Internal error", Some("the model is overloaded"));
        assert_eq!(decide(&Facts { agent: Some(VendorId::Omp), ..facts(&omp) }), EIGHT);
        assert_eq!(decide(&facts(&omp)), Verdict::Never(Why::Unknown), "no agent is known: the words are omp's own");
        // The details as a bare string, and in `message`.
        let bare = Failure { code: INTERNAL_ERROR, message: "Internal error".into(), data: Some(json!("fetch failed")) };
        assert_eq!(decide(&facts(&bare)), EIGHT);
        let named = Failure { code: INTERNAL_ERROR, message: "Internal error".into(), data: Some(json!({"message": "ECONNRESET"})) };
        assert_eq!(decide(&facts(&named)), EIGHT);
        // Upper and lower case are one.
        assert_eq!(verdict("OVERLOADED_ERROR: OVERLOADED"), EIGHT);
        assert_eq!(verdict("Fetch Failed"), EIGHT);
    }

    #[test]
    fn it_waits_8_then_16_then_32_seconds_and_then_no_more() {
        let said = failure(INTERNAL_ERROR, "ECONNRESET", None);
        let after = |tried: u32| decide(&Facts { tried, ..facts(&said) });
        assert_eq!(after(0), Verdict::Retry(Duration::from_secs(8)));
        assert_eq!(after(1), Verdict::Retry(Duration::from_secs(16)));
        assert_eq!(after(2), Verdict::Retry(Duration::from_secs(32)));
        assert_eq!(after(3), Verdict::Never(Why::TriesUsed));
        assert_eq!(after(4), Verdict::Never(Why::TriesUsed));
        assert_eq!(after(u32::MAX), Verdict::Never(Why::TriesUsed));
        assert_eq!(TRIES as usize, WAITS.len());
    }

    #[test]
    fn a_turn_that_did_something_or_was_stopped_is_never_sent_again() {
        let said = failure(INTERNAL_ERROR, "ECONNRESET", None);
        assert_eq!(decide(&Facts { did_something: true, ..facts(&said) }), Verdict::Never(Why::Did));
        assert_eq!(decide(&Facts { stopped: true, ..facts(&said) }), Verdict::Never(Why::Stopped));
        // The person's own Stop is the first reason, whatever else is so.
        assert_eq!(decide(&Facts { stopped: true, did_something: true, tried: 9, ..facts(&said) }), Verdict::Never(Why::Stopped));
        assert_eq!(decide(&Facts { did_something: true, tried: 9, ..facts(&said) }), Verdict::Never(Why::Did));
    }

    #[test]
    fn a_failure_that_is_the_persons_to_mend_is_never_sent_again_also_where_it_says_a_word_of_the_table() {
        let never = |code: i64, message: &str, why: Why| {
            assert_eq!(decide(&facts(&failure(code, message, None))), Verdict::Never(why), "{message:?}");
        };
        // Signed out, by its code and by its words.
        never(-32000, "Authentication required", Why::SignedOut);
        never(INTERNAL_ERROR, "authentication_error: invalid x-api-key", Why::SignedOut);
        never(INTERNAL_ERROR, "HTTP 401 Unauthorized", Why::SignedOut);
        never(INTERNAL_ERROR, "403 Forbidden", Why::SignedOut);
        never(INTERNAL_ERROR, "claude is not signed in: use /login", Why::SignedOut);
        never(INTERNAL_ERROR, "529 overloaded_error: and then your token has expired", Why::SignedOut);
        // A limit of any kind, which is `build50`'s.
        never(INTERNAL_ERROR, "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h", Why::Limit);
        never(INTERNAL_ERROR, "429 Too Many Requests: retry after 90", Why::Limit);
        never(INTERNAL_ERROR, "You exceeded your current quota (insufficient_quota). Try again in 45m.", Why::Limit);
        never(INTERNAL_ERROR, "RESOURCE_EXHAUSTED: fast requests limit reached", Why::Limit);
        never(INTERNAL_ERROR, "529 overloaded_error: you hit your usage limit", Why::Limit);
        never(INTERNAL_ERROR, "ECONNRESET while reading the billing page", Why::Limit);
        // The session: held by another program, or gone.
        never(INTERNAL_ERROR, "the session is in use (s-1)", Why::SessionLost);
        never(INTERNAL_ERROR, "Invalid request: This Codex session is in use by another Codex client. (thread x already has an active writer)", Why::SessionLost);
        never(INTERNAL_ERROR, "No conversation found with session ID: 5c2e", Why::SessionLost);
        never(INTERNAL_ERROR, "ACP session load was cancelled: ECONNRESET", Why::SessionLost);
        // A model that is not to be had.
        never(INTERNAL_ERROR, "model_not_found: The model 'gpt-5-preview' does not exist or you do not have access to it", Why::ModelGone);
        never(INTERNAL_ERROR, "Model not available: This model is not available on your plan", Why::ModelGone);
        never(INTERNAL_ERROR, "not_found_error: model: claude-3-opus-20240229", Why::ModelGone);
        // A refusal for what was asked.
        never(INTERNAL_ERROR, "overloaded_error: the response was a refusal", Why::Refused);
        never(INTERNAL_ERROR, "blocked by the content policy: fetch failed", Why::Refused);
        // A request that is not taken, by its code and by its words.
        for code in [-32700, -32600, -32601, -32602] {
            never(code, "overloaded_error", Why::BadRequest);
        }
        never(INTERNAL_ERROR, "API Error: 400 {\"type\":\"error\",\"error\":{\"type\":\"invalid_request_error\",\"message\":\"prompt is too long: 215000 tokens > 200000 maximum\"}}", Why::BadRequest);
        never(INTERNAL_ERROR, "413 Payload Too Large: fetch failed", Why::BadRequest);
        never(INTERNAL_ERROR, "bad request: socket hang up", Why::BadRequest);
    }

    #[test]
    fn what_the_table_does_not_know_is_not_sent_again() {
        for said in [
            "",
            "   ",
            "it failed",
            "Internal error",
            "Something went wrong",
            "unknown error",
            "error",
            "the agent does not read what is said to it",
            "no answer",
            "terminated",
            "ENOENT: no such file or directory, open 'notes.md'",
            "stream disconnected before completion",
            "connection refused (os error 61)",
            "the server is a little busy today",
            "504 Gateway Timeout",
        ] {
            assert_eq!(verdict(said), Verdict::Never(Why::Unknown), "{said:?} is not known to be the service's");
        }
        // A failure that says nothing at all, by every code.
        for code in [0, -1, -32000 + 1, -32603, i64::MIN, i64::MAX] {
            let said = failure(code, "", None);
            assert!(matches!(decide(&facts(&said)), Verdict::Never(_)), "code {code}");
        }
    }

    #[test]
    fn a_word_is_a_word_and_not_the_letters_inside_another() {
        for said in [
            "preoverloaded_errors",
            "overloaded_error_handler failed to start",
            "myeconnreset",
            "econnreset_handler is not a function",
            "refetch failed",
            "fetch failedx",
            "unsocket hang upon",
            "bad gatewayx",
            "internal server errors",
            "service unavailable_for_legal_reasons",
        ] {
            assert_eq!(verdict(said), Verdict::Never(Why::Unknown), "{said:?}");
        }
        // The same words with a break of any kind round them are found.
        for said in ["(econnreset)", "[overloaded_error]", "\"fetch failed\"", "ECONNRESET.", "error:fetch failed;", "\nsocket hang up\n", "x/bad gateway/y"] {
            assert_eq!(verdict(said), EIGHT, "{said:?}");
        }
        // A number is a number: 4000 is no 400, and 1400 no 400, and a request id with 400 in it is none either.
        assert_eq!(verdict("fetch failed [request_id: req_01400abc]"), EIGHT);
        assert_eq!(verdict("fetch failed at line 4000"), EIGHT);
        assert_eq!(verdict("fetch failed after 400 ms"), Verdict::Never(Why::BadRequest), "a number that stands alone is a status");
    }

    #[test]
    fn a_hostile_failure_is_read_to_a_bound_and_never_taken_for_more_than_it_says() {
        // A failure of a megabyte, with the service's word at its very end: not read that far, so it is not known.
        let long = format!("{}fetch failed", "a".repeat(1 << 20));
        assert_eq!(verdict(&long), Verdict::Never(Why::Unknown));
        // With the word at its start, it is the word that is read, and it is known.
        let long = format!("fetch failed. {}", "a".repeat(1 << 20));
        assert_eq!(verdict(&long), EIGHT);
        // A Never past the bound is not read either; the table is what answers, and it is the same for the next word.
        let long = format!("fetch failed {} rate limit", "a".repeat(1 << 20));
        assert_eq!(verdict(&long), EIGHT);
        // A cut that would fall inside a character falls before it: nothing panics at any length round the bound.
        for pad in 0..8 {
            let wide = format!("{}{}", "x".repeat(READ - 4 + pad), "\u{1f4a5}".repeat(40));
            assert_eq!(verdict(&wide), Verdict::Never(Why::Unknown), "{pad}");
            let lone = format!("{}{}", "\u{e9}".repeat(READ / 2 + pad), "fetch failed");
            assert_eq!(verdict(&lone), Verdict::Never(Why::Unknown), "{pad}");
        }
        // Escapes, NULs and other controls inside a word break it; they do not make a word.
        assert_eq!(verdict("overloaded_\u{1b}[0merror"), Verdict::Never(Why::Unknown));
        assert_eq!(verdict("fetch\0failed"), Verdict::Never(Why::Unknown));
        assert_eq!(verdict("fetch\u{200b} failed"), Verdict::Never(Why::Unknown), "a zero-width space is not a space");
        // Look-alikes in other scripts are other letters.
        assert_eq!(verdict("f\u{435}tch failed"), Verdict::Never(Why::Unknown));
        assert_eq!(verdict("\u{212a}ECONNRESET"), Verdict::Never(Why::Unknown), "the Kelvin sign is a letter of its own that only Unicode lower-cases to a k");
        // Words that set the table against itself: the Never wins, whatever is said first.
        assert_eq!(verdict("fetch failed. fetch failed. rate_limit_error"), Verdict::Never(Why::Limit));
        assert_eq!(verdict("{\"details\": \"overloaded_error\", \"details\": \"unauthorized\"}"), Verdict::Never(Why::SignedOut));
        // A JSON body of a few thousand keys is no more than text.
        let body = format!("{{{}}} fetch failed", (0..2000).map(|key| format!("\"k{key}\":{key}")).collect::<Vec<_>>().join(","));
        assert!(matches!(verdict(&body), Verdict::Never(_)));
        // Details as long as a message are cut the same way.
        let more = Failure { code: INTERNAL_ERROR, message: "Internal error".into(), data: Some(json!({"details": format!("{}fetch failed", "z".repeat(1 << 20))})) };
        assert_eq!(decide(&facts(&more)), Verdict::Never(Why::Unknown));
        let early = Failure { code: INTERNAL_ERROR, message: "Internal error".into(), data: Some(json!({"details": format!("fetch failed. {}", "z".repeat(1 << 20))})) };
        assert_eq!(decide(&facts(&early)), EIGHT);
        // Details that are no text (a number, a list, null) are none.
        for data in [json!(7), json!([1, 2]), Value::Null, json!({"details": 5}), json!({"details": null})] {
            let odd = Failure { code: INTERNAL_ERROR, message: "Internal error".into(), data: Some(data) };
            assert_eq!(decide(&facts(&odd)), Verdict::Never(Why::Unknown));
        }
    }

    #[test]
    fn the_head_of_a_text_never_cuts_a_character_in_two() {
        assert_eq!(head("abc", 10), "abc");
        assert_eq!(head("abc", 2), "ab");
        assert_eq!(head("", 0), "");
        assert_eq!(head("\u{e9}\u{e9}", 3), "\u{e9}");
        assert_eq!(head("\u{1f4a5}", 3), "");
        assert_eq!(head("a\u{1f4a5}", 4), "a");
        assert_eq!(head("a\u{1f4a5}", 5), "a\u{1f4a5}");
    }

    #[test]
    fn why_is_told_in_a_word_of_its_own_for_each_reason() {
        let all = [
            Why::Stopped,
            Why::Did,
            Why::TriesUsed,
            Why::SignedOut,
            Why::Limit,
            Why::SessionLost,
            Why::ModelGone,
            Why::Refused,
            Why::BadRequest,
            Why::Unknown,
        ];
        let words: std::collections::HashSet<_> = all.iter().map(|why| why.slug()).collect();
        assert_eq!(words.len(), all.len());
    }
}

//! Whose failure a failed run was: its own, or that of the agent's provider, of a limit, or of the network (`Blame`), told from what the run's note says.
//!
//! The guard switches an Automation off after `GUARD_AFTER` failures one after another (`failures_in_a_row`), because one that cannot work would go on being started, and an agent woken and
//! billed, every time it is due. A night in which the provider is down, a limit is used up or the network is gone fails every run of every Automation and says nothing of whether any of them
//! works: the ones it switched off had done nothing wrong. So only what the run itself failed counts, and a failure of the other three kinds neither counts nor ends the count.
//!
//! The note of such a run is the agent's own sentence (`scheduler::look_of`), so the tables read the sentences that real agents and providers say: the ones that the words of the Thread are
//! pinned with (`chat_states/error_shapes/`, which the tests here walk). A sentence of Cursio's own, and what a person's own program or check printed, is the run's whatever words are in it. What
//! the tables do not know is the run's too: a failure of an unknown kind keeps counting, so that the guard still stops an Automation that cannot work.

/// What a failed run failed from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blame {
    /// The run itself: its program ended with a code, its check failed, its agent stopped with an error that the tables do not know (a sign-in that was lost, a model that is gone).
    Itself,
    /// The provider of the agent's model failed: it was overloaded or answered with an error of its own.
    Provider,
    /// A limit stopped it: a rate limit, or the allowance of a plan used up. It lifts by itself.
    Limit,
    /// The network under the agent failed: the connection dropped or did not answer in time, or the name of the host was not found.
    Network,
}

/// How much of a note is read: a failure is a line or two, and what is past this is not looked at (so a word there is not a row, and the failure keeps counting).
pub(super) const READ: usize = 4096;

/// What Cursio says of a run itself, and what a program prints: read first, and never taken for the world's. A program that ended with a code (`scheduler::look_of`), a free check that failed (it
/// is a person's program, and may say any word), and the server that stopped while the run was on.
pub(super) const OWN: &[&str] = &["ended with code", "its check failed", "background server stopped"];

/// The provider answered with an error of its own, or said that it is overloaded: Anthropic's and Claude Code's `overloaded_error`, `api_error` and `Internal server error`, OpenAI's `The server had an
/// error`, Google's `An internal error has occurred`, DeepSeek's `Server Error`, the router's `No healthy deployment`. Each is a word that a real failure says (`chat_states/error_shapes/`).
pub(super) const PROVIDER: &[&str] = &[
    "overloaded",
    "overloaded_error",
    "api_error",
    "internal server error",
    "server error",
    "the server had an error",
    "an internal error has occurred",
    "no healthy deployment",
    "bad gateway",
    "service unavailable",
    "upstream server error",
];

/// The network under the agent failed: Node's and the system's own words for a dropped or refused connection, a time that ran out, a name that was not found, and what the Rust and Python libraries
/// say round them; the sentences of Windows for the same.
pub(super) const NETWORK: &[&str] = &[
    "econnreset",
    "econnrefused",
    "etimedout",
    "enotfound",
    "eai_again",
    "socket hang up",
    "fetch failed",
    "connection error",
    "connection reset by peer",
    "connection refused",
    "connection timed out",
    "connection closed by",
    "no route to host",
    "could not resolve hostname",
    "request timed out",
    "deadline_exceeded",
    "stream disconnected",
    "network error",
    "error sending request",
    "an existing connection was forcibly closed by the remote host",
    "a connection attempt failed",
    "no connection could be made because the target machine actively refused it",
    "os error 10054",
    "os error 10060",
    "os error 10061",
];

impl Blame {
    /// Whether a failure of this kind counts toward the guard: only the run's own does.
    pub fn counts(self) -> bool {
        self == Blame::Itself
    }

    /// What the note of a run that failed says it failed from. Nothing known in it is the run's own.
    pub fn of(said: &str) -> Blame {
        let said = looked_at(said).to_lowercase();
        let said = said.as_str();
        if OWN.iter().any(|own| said.contains(own)) {
            Blame::Itself
        } else if crate::accounts::is_rate_limit_error(said) {
            Blame::Limit
        } else if says_any(said, NETWORK) {
            Blame::Network
        } else if says_any(said, PROVIDER) {
            Blame::Provider
        } else {
            Blame::Itself
        }
    }
}

/// The first `READ` bytes of `text`, or fewer where that would cut a character in two. It is for text that is LOOKED THROUGH and is never shown, which is why it is no grapheme cut.
fn looked_at(text: &str) -> &str {
    let mut end = text.len().min(READ);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn says_any(said: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| has(said, phrase))
}

/// Whether `said` has `phrase` in it as a word or words of its own: where the phrase begins or ends with a letter, a digit or an underscore, the character next to it is none of them. `econnreset` is
/// not `econnreset_handler`, and `overloaded` is not `overloaded_error` (which is a row of its own).
pub(super) fn has(said: &str, phrase: &str) -> bool {
    let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let (first, last) = match (phrase.chars().next(), phrase.chars().next_back()) {
        (Some(first), Some(last)) => (is_word(first), is_word(last)),
        _ => return false,
    };
    said.match_indices(phrase).any(|(at, _)| {
        let before = said[..at].chars().next_back();
        let after = said[at + phrase.len()..].chars().next();
        !((first && before.is_some_and(is_word)) || (last && after.is_some_and(is_word)))
    })
}

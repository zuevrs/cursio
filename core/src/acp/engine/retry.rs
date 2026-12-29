//! Whether a turn that failed may be sent again by itself, and after how long (`build53_retry_after_failure`, his growth point `g_retry`).
//!
//! This first part is only the DECISION, from the facts of the failed turn: it has no window in it, no clock and no switch (the part that
//! asks it and does what it says, `Engine::try_again`, is further down this file).
//!
//! The rule is the narrow one. A turn is sent again only when the SERVICE failed (it was overloaded, answered with a server error of its
//! own, or the connection dropped) AND the agent had said and done nothing in the turn yet, so that the same message once more cannot do
//! a thing twice. Where the agent says what failed in a field of its own (Claude Code's `errorKind`, Codex's `codexErrorInfo`, omp's
//! `httpStatus`: `Facts::cause`, b746), that is read first and the words of its message are not looked at. What this table does not know
//! is not retried (`Why::Unknown`): a word is a row only where a test in the tree shows an
//! agent saying it (`Row::seen`, and `every_row_is_said_where_it_says_it` reads that file), and a failure that is a limit, a sign-in, a
//! lost session, a model that is gone, a refusal or a bad request is NEVER retried, also where a row would match it.

use super::*;
use crate::vendors::{FailureCause, VendorId};

/// Each Thread moves the waits a little from the other Threads' (`spread::spread`), so that Threads of one agent that failed together do not ask again together.
mod spread;
mod boundary;
mod receipt;
mod delivery;
#[cfg(test)]
mod pipe;
use boundary::{has, says_any};
use spread::{seed_of, spread};

/// How many times one message is sent again after its first send failed. Whatever the failure, the message goes out at most this
/// many times more, and then today's error card stays.
pub(super) const TRIES: u32 = 3;

/// How long it waits before the first, the second and the third try: doubling from 8 s, a little under a minute in all. This is the table's wait: a Thread waits it moved by up to a fifth
/// either way, by its session (`spread::spread`, applied where the wait begins in `Engine::try_again`).
pub(super) const WAITS: [Duration; TRIES as usize] = [Duration::from_secs(8), Duration::from_secs(16), Duration::from_secs(32)];

/// How many times a message that the agent refused for being busy is sent again (b849). They are counted apart from `TRIES`, which is the table's.
pub(super) const BUSY_TRIES: u32 = 3;

/// How long after the refusal for being busy the message is sent again: the turn that kept the agent busy is nearly over (a refusal comes when a turn
/// of the agent's own has just begun or is ending), and there is nothing for the person to decide in the time.
pub(super) const BUSY_WAIT: Duration = Duration::from_millis(300);

/// How many times a message that OpenCode 2 refused because a prompt of its session is still at work is sent again, one try for each second: what is at work is a turn that the agent began
/// by itself (`own_turn.rs`), which ends when the agent has said all it has to say of what a helper reported, and that may be many seconds. Counted apart from `BUSY_TRIES`.
pub(super) const ACTIVE_PROMPT_TRIES: u32 = 90;

/// The pause between two of those tries.
pub(super) const ACTIVE_PROMPT_WAIT: Duration = Duration::from_secs(1);

/// The code that omp's adapter gives a prompt that comes while a turn of its own runs (`RequestError.sessionBusy`: its data say `session_busy`).
const SESSION_BUSY: i64 = -32003;

/// A refusal hint can be attached to a transport error. Loss of the
/// response takes precedence even on the short busy retry path.
fn response_lost(failure: &Failure) -> bool {
    if boundary::uncertain(&failure.message, READ) {
        return true;
    }
    let Some(data) = failure.data.as_ref() else { return false };
    // A bridge may preserve the app-server ErrorNotification inside RPC data.
    // A provider-owned retry also rules out a second client send.
    data.get("willRetry").is_some_and(|flag| flag.as_bool() == Some(true))
        || diagnostic_lost(data)
        || data.get("error").is_some_and(diagnostic_lost)
}

fn diagnostic_lost(data: &Value) -> bool {
    if let Some(line) = data.as_str() {
        return boundary::uncertain(line, READ);
    }
    if ["details", "message", "additionalDetails", "additional_details"].iter()
        .filter_map(|key| data.get(*key).and_then(Value::as_str))
        .any(|line| boundary::uncertain(line, READ))
    {
        return true;
    }
    // Match the same enum spellings as the vendor classifier. Inspect
    // every key: an earlier transport hint can hide a second, terminal tag.
    ["codexErrorInfo", "codex_error_info"].iter().filter_map(|key| data.get(*key)).any(|info| {
        info.as_str().is_some_and(boundary::disconnected)
            || info.as_object().is_some_and(|fields| fields.keys().any(|key| boundary::disconnected(key)))
    })
}

/// Whether the agent refused the message because it is at work on a turn of its own: by the reason that omp's adapter puts in the data of the failure,
/// or by the code with the word `busy` in what it says, or by what OpenCode 2 says of a prompt that is active (`is_active_prompt`). What it refused it did not take, so the same
/// message may be sent again, and nothing is done twice.
pub(super) fn is_busy_refusal(failure: &Failure) -> bool {
    let text = words_of(failure);
    if response_lost(failure) || boundary::expired(&text) {
        return false;
    }
    let reason = failure.data.as_ref().and_then(|data| data.get("reason")).and_then(Value::as_str);
    reason == Some("session_busy") || (failure.code == SESSION_BUSY && has(&text, "busy")) || is_active_prompt(failure)
}

/// Whether the agent refused the message because a prompt of its session is still at work: OpenCode 2 answers `Internal error: Session already has an active ACP prompt: ses_...` (code
/// -32603, the data say `{"service": "session"}`, 2.4.4) to a message that comes while a turn that it began by itself is on, or one that is not over yet. Codex's `already has an
/// active writer` is another thing (a second client), and is no refusal of this kind.
pub(super) fn is_active_prompt(failure: &Failure) -> bool {
    let said = words_of(failure);
    failure.code == INTERNAL_ERROR && has(&said, "already has an active") && has(&said, "prompt")
}

/// What is known of a turn that failed, when it failed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Facts<'a> {
    /// Which agent it is, where the engine knows (its card), for the words that one agent alone says.
    pub agent: Option<VendorId>,
    pub failure: &'a Failure,
    /// What the failure's own fields say it was, where its card knows how its agent says it (`Engine::cause_of`): the agent's own word for what
    /// happened, which is read before the words of its message are (b746).
    pub cause: Option<FailureCause>,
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

#[cfg(test)]
impl Why {
    /// The word of it in the tests.
    fn slug(self) -> &'static str {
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
    /// A whole failure as the tree shows it said: `words` is in it, and it is retried. Only a test build has it: the tests prove every row.
    #[cfg(test)]
    pub sample: &'static str,
    /// The file of the tree where a test has `sample` in it, which is the proof that an agent says it.
    #[cfg(test)]
    pub seen: &'static str,
}

/// The table of what is said. A new row needs a `sample` that a test in the tree already has (or one the row's own commit adds).
pub(super) const ROWS: &[Row] = &[
    // The service says it is overloaded: Anthropic's own type of the failure, which Claude Code and omp pass on word for word.
    Row {
        agent: None,
        words: "overloaded_error",
        kind: Kind::Server,
        #[cfg(test)]
        sample: "529 overloaded_error: Overloaded",
        #[cfg(test)]
        seen: "core/src/acp/tests/omp_retry_line.rs",
    },
    // omp over ACP wraps the same failure as an internal error with its reason in the details.
    Row {
        agent: Some(VendorId::Omp),
        words: "the model is overloaded",
        kind: Kind::Server,
        #[cfg(test)]
        sample: "the model is overloaded",
        #[cfg(test)]
        seen: "core/src/acp/tests/dialects.rs",
    },
    // omp over RPC says that it is retryable in so many words, after the model and the status that it tells.
    Row {
        agent: Some(VendorId::Omp),
        words: ", retryable)",
        kind: Kind::Server,
        #[cfg(test)]
        sample: "Overloaded (claude-sonnet-4-5, HTTP 529, retryable)",
        #[cfg(test)]
        seen: "core/src/acp/omp_rpc.rs",
    },
    // The three statuses of a server that failed by itself, by their words.
    Row {
        agent: None,
        words: "internal server error",
        kind: Kind::Server,
        #[cfg(test)]
        sample: "500 Internal Server Error",
        #[cfg(test)]
        seen: "core/src/acp/tests/omp_retry_line.rs",
    },
    Row {
        agent: None,
        words: "bad gateway",
        kind: Kind::Server,
        #[cfg(test)]
        sample: "HTTP 502 Bad Gateway: upstream server error",
        #[cfg(test)]
        seen: "src/chat_states.rs",
    },
    Row {
        agent: None,
        words: "service unavailable",
        kind: Kind::Server,
        #[cfg(test)]
        sample: "503 Service Unavailable",
        #[cfg(test)]
        seen: "core/src/acp/tests/omp_retry_line.rs",
    },
    Row {
        agent: None,
        words: "upstream server error",
        kind: Kind::Server,
        #[cfg(test)]
        sample: "HTTP 502 Bad Gateway: upstream server error",
        #[cfg(test)]
        seen: "src/chat_states.rs",
    },
    // The connection dropped: Node's own words for it, which the agents that run on Node print as they are.
    Row {
        agent: None,
        words: "econnreset",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "Connection reset by peer (ECONNRESET) [request_id: req_019abcxyz99]",
        #[cfg(test)]
        seen: "src/chat_states.rs",
    },
    Row {
        agent: None,
        words: "connection reset by peer",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "read ECONNRESET: connection reset by peer",
        #[cfg(test)]
        seen: "src/chat_states.rs",
    },
    Row {
        agent: None,
        words: "socket hang up",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "it failed: ECONNRESET: socket hang up",
        #[cfg(test)]
        seen: "src/chat_states.rs",
    },
    Row { agent: None, words: "fetch failed", kind: Kind::Connection, #[cfg(test)] sample: "fetch failed", #[cfg(test)] seen: "src/chat_states.rs" },
    Row {
        agent: None,
        words: "request timed out",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "Request timed out",
        #[cfg(test)]
        seen: "core/src/acp/tests/omp_retry_line.rs",
    },
    // Windows says a dropped connection in its own words, which what runs there prints as the system gave them (a Rust client writes `... connection error: An existing connection was forcibly closed by the remote host.
    // (os error 10054)`), and in the language of the PC when it is not English: the number of the error is the one word that stays (`tests` below have each as such a client gives it).
    Row {
        agent: None,
        words: "an existing connection was forcibly closed by the remote host",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "An existing connection was forcibly closed by the remote host. (os error 10054)",
        #[cfg(test)]
        seen: "core/src/acp/engine/retry.rs",
    },
    Row {
        agent: None,
        words: "os error 10054",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "Eine vorhandene Verbindung wurde vom Remotehost geschlossen. (os error 10054)",
        #[cfg(test)]
        seen: "core/src/acp/engine/retry.rs",
    },
    Row {
        agent: None,
        words: "a connection attempt failed",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "A connection attempt failed because the connected party did not properly respond after a period of time, or established connection failed because connected host has failed to respond. (os error 10060)",
        #[cfg(test)]
        seen: "core/src/acp/engine/retry.rs",
    },
    Row {
        agent: None,
        words: "os error 10060",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "Ein Verbindungsversuch ist fehlgeschlagen, da die Gegenstelle nach einer bestimmten Zeitspanne nicht richtig reagiert hat, oder die hergestellte Verbindung war fehlerhaft, da der verbundene Host nicht reagiert hat. (os error 10060)",
        #[cfg(test)]
        seen: "core/src/acp/engine/retry.rs",
    },
    Row {
        agent: None,
        words: "no connection could be made because the target machine actively refused it",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "No connection could be made because the target machine actively refused it. (os error 10061)",
        #[cfg(test)]
        seen: "core/src/acp/engine/retry.rs",
    },
    Row {
        agent: None,
        words: "os error 10061",
        kind: Kind::Connection,
        #[cfg(test)]
        sample: "Es konnte keine Verbindung hergestellt werden, da der Zielcomputer die Verbindung verweigerte. (os error 10061)",
        #[cfg(test)]
        seen: "core/src/acp/engine/retry.rs",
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
    if boundary::expired(&text) {
        return Verdict::Never(Why::SignedOut);
    }
    if response_lost(facts.failure)
        && facts.cause.is_none_or(|cause| refused_by(cause).is_none())
    {
        return Verdict::Never(never(facts.failure, &text).unwrap_or(Why::Unknown));
    }
    // A kind that the agent said is the answer, and its words are not looked at: a reworded message is no other failure. The one kind that is
    // looked behind is a sign-in that was said of a block page of the edge: an agent says it for any 403 that met a request it had signed, and
    // that page is the edge refusing this one request (`edge_refusal`), so its words are read.
    if let Some(cause) = facts.cause.filter(|cause| *cause != FailureCause::SignedOut || !edge_refusal(&text)) {
        return match refused_by(cause) {
            Some(why) => Verdict::Never(why),
            None => Verdict::Retry(WAITS[facts.tried as usize]),
        };
    }
    if let Some(why) = never(facts.failure, &text) {
        return Verdict::Never(why);
    }
    if said_by(facts.agent, &text).is_some() {
        return Verdict::Retry(WAITS[facts.tried as usize]);
    }
    Verdict::Never(Why::Unknown)
}

/// Why a failure of this cause is never asked again; the two causes that are the service's own may be (`None`).
fn refused_by(cause: FailureCause) -> Option<Why> {
    match cause {
        FailureCause::SignedOut => Some(Why::SignedOut),
        FailureCause::RateLimit | FailureCause::PlanLimit => Some(Why::Limit),
        FailureCause::ModelGone => Some(Why::ModelGone),
        FailureCause::BadRequest => Some(Why::BadRequest),
        FailureCause::ServiceBusy | FailureCause::ConnectionLost => None,
    }
}

/// What the service did, by the first row of the table that is in what the failure says: for the line that tells the person why it waits.
pub(super) fn kind_of(agent: Option<VendorId>, failure: &Failure) -> Option<Kind> {
    said_by(agent, &words_of(failure))
}

fn said_by(agent: Option<VendorId>, text: &str) -> Option<Kind> {
    // A block page of the edge is the service not letting this request through, and it is no row of the table: its words are not an agent's.
    ROWS.iter().find(|row| row.says(agent, text)).map(|row| row.kind).or_else(|| is_edge_block(text).then_some(Kind::Server))
}

/// What a failure says that is never to be asked again, whatever else it says. It is looked for before the table is: a limit that
/// is worded with an `overloaded_error` in it is a limit.
fn never(failure: &Failure, text: &str) -> Option<Why> {
    // The code of "authentication is required" and a word like `authenticate` say a sign-in for every agent, but not under the 403 of a block page
    // of the edge, which is no refusal of the person (`edge_refusal`): the words of such a page that are a sign-in of their own still are.
    if says_signed_out(text)
        || crate::vendors::is_signed_out_error(failure.code, failure.data.as_ref())
        || (failure.wants_signing_in() && !is_edge_block(text))
    {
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
    // A key that is not there at all, by the whole sentence of each agent that says it so and with no word that is a sign-in of itself (`/login`): dsh's router with no key for its route, and Gemini CLI with
    // none set. A bare `no api key` or `missing api key` was read as a sign-in for every agent, and a tool or another agent that words another problem so was given the sign-in and never sent again.
    "no api key for provider route",
    "api key is missing",
    "authentication_error",
    "unauthorized",
    "forbidden",
    "permission_error",
    "token has expired",
    "401",
    "403",
];

/// How a refusal of the service and a block page of the edge in front of it both give their status: `403 Forbidden`.
const REFUSAL_STATUS: &[&str] = &["403", "forbidden"];

/// What a page of an edge network (Cloudflare) that blocks a request says besides its status: its own name, the id of the request that its
/// header carries, and the titles of its two pages, the block (`Attention Required!`) and the check (`Just a moment...`).
const EDGE_MARKS: &[&str] = &["cloudflare", "cf-ray", "attention required", "just a moment"];

/// Whether the failure is the page that an edge network puts in front of a service when it blocks a request: a 403 that also says whose
/// page it is. That is the edge's refusal of this one request and not the service's refusal of the person, and the same request a little
/// later is let through, so, unlike a plain `403 Forbidden` (a key that is not taken), it is the kind that is sent again.
fn is_edge_block(text: &str) -> bool {
    says_any(text, REFUSAL_STATUS) && says_any(text, EDGE_MARKS)
}

/// Whether the failure is a block page of the edge (`is_edge_block`) that says no word of a sign-in besides its 403 (`says_signed_out`). Whatever the
/// agent calls such a failure (the code of "authentication is required", `Failed to authenticate`, a kind of signed out), it is the edge refusing this one
/// request, and signing in changes nothing; Claude Code words it so for the page of a firewall.
fn edge_refusal(text: &str) -> bool {
    is_edge_block(text) && !says_signed_out(text)
}

/// `edge_refusal` for a failure: the engine does not tell such a page as a sign-in (`Engine::cause_of`).
pub(super) fn is_edge_refusal(failure: &Failure) -> bool {
    edge_refusal(&words_of(failure))
}

/// Whether `text` says that the person is not signed in (`SIGNED_OUT`), where the 403 of an edge's block page is not such a word: only the
/// words of its status are let through, so that a page that also says `invalid x-api-key` or `/login` is still a sign-in.
fn says_signed_out(text: &str) -> bool {
    let edge = is_edge_block(text);
    SIGNED_OUT.iter().any(|phrase| !(edge && REFUSAL_STATUS.contains(phrase)) && has(text, phrase))
}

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

// ---- the engine: the wait and the new send --------------------------------------------------------------------------------

/// How the waits go: as the table says, or as a test wants them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    /// 8, 16 and 32 seconds, each moved by up to a fifth either way for the Thread's session (`spread::spread`).
    #[default]
    Real,
    /// Each wait lasts this long, and what a window is told is that long in whole seconds (a test of the real thing, quickly).
    Each(Duration),
    /// The wait never ends and is told as the table has it, as 8 s for the first, so that a picture of it can be taken at leisure.
    Held,
    /// Nothing is sent again, whatever the setting says: for a run of the suite whose stand-in fails a turn on purpose to show its card, and
    /// whose picture or line would otherwise wait for 8 s first (`CURSIO_RETRY_WAIT_MS=off` in its environment).
    Off,
}

impl Pace {
    /// What the environment of a test says (`CURSIO_RETRY_WAIT_MS`: a number of milliseconds, `hold` or `off`); anything else is the real pace.
    pub fn of_env(value: Option<&str>) -> Pace {
        match value.map(str::trim) {
            Some("hold") => Pace::Held,
            Some("off") => Pace::Off,
            Some(ms) => ms.parse::<u64>().map_or(Pace::Real, |ms| Pace::Each(Duration::from_millis(ms))),
            None => Pace::Real,
        }
    }
}

/// A failed turn that waits to be sent again.
pub(super) struct Wait {
    /// When it is sent: none where the wait is held for a picture (`Pace::Held`).
    until: Option<Duration>,
    /// What it failed with: where the wait ends in another way (a Stop, a message, the agent doing something), this is what the turn ends with.
    failure: Failure,
    /// The whole seconds that a window was last told were left.
    told: u64,
    /// Which try is waited for, from 1.
    attempt: u32,
    /// Whether it is the short pause after a refusal for being busy (`BUSY_WAIT`): nothing is told of it, and what the agent says meanwhile does not end it.
    busy: bool,
}

/// What an engine keeps to send a turn again: the message, how often it went, whether the agent has done anything since, and the wait.
#[derive(Default)]
pub(super) struct Again {
    /// Asked at each failure whether it is on, so that a change of the setting reaches a Thread that is open. None: never (the engine of
    /// a program that has no window to say it, and every test that does not ask for it).
    by: Option<fn() -> bool>,
    pace: Pace,
    /// The message of the turn that is at work, to be sent as it was.
    saying: Option<Saying>,
    delivery: Option<delivery::Delivery>,
    /// How many times it was sent again.
    tried: u32,
    /// How many times it was sent again after the agent refused it for being busy (`BUSY_TRIES`).
    busy_tried: u32,
    /// Whether the agent said or did anything since the last send.
    did: bool,
    /// A provider wait acknowledges the prompt without producing an answer.
    provider_waited: bool,
    receipt: receipt::Receipt,
    // A delayed frame can be the first thing heard after the next send.
    reply_turns: receipt::ReplyTurns,
    /// Whether it did so in a session that the Thread holds: its own, a helper's that it knows, or one that an update does not name. What the agent says of a session that the Thread does not hold is left
    /// out of the Thread (`Engine::updated`): it keeps the turn from being sent again (`did`), but it is no answer, and a turn that has nothing else in it was answered with nothing.
    did_here: bool,
    pub(super) waiting: Option<Wait>,
}

impl Again {
    pub(super) fn observe_reply(&mut self, words: &str, turn: Option<&str>) {
        self.receipt.observe(words);
        if self.receipt.visible() {
            self.reply_turns.observe(turn);
        }
    }

    pub(super) fn provider_wait(&mut self) {
        self.provider_waited = true;
    }

    fn limit(&self) -> u32 {
        if self.receipt.reopened() { 1 } else { TRIES }
    }

    pub(super) fn session_opened(&mut self, reopened: bool) {
        self.receipt.opened(reopened);
    }

    pub(super) fn question(&mut self) {
        if self.saying.is_some() {
            self.receipt.interaction();
        }
    }

    pub(super) fn unread(&mut self, line: &str) {
        if self.saying.is_some() {
            self.receipt.unread(line);
        }
    }

    /// Keep the replay boundary and previous reply across sends.
    pub(super) fn begin(&mut self, saying: &Saying) {
        self.receipt.begin();
        *self = Again {
            receipt: std::mem::take(&mut self.receipt),
            by: self.by,
            pace: self.pace,
            reply_turns: std::mem::take(&mut self.reply_turns),
            saying: Some(saying.clone()),
            ..Again::default()
        };
    }

    /// The turn is over for good.
    pub(super) fn finish(&mut self) {
        *self = Again { by: self.by, pace: self.pace, reply_turns: std::mem::take(&mut self.reply_turns), ..Again::default() };
    }

    /// Whether these are the words of the turn that is at work: the message that this engine itself handed the agent, which a list of what the agent holds
    /// (omp's `queue_update`) may name, and which the Thread shows already.
    pub(super) fn is_words(&self, text: &str) -> bool {
        self.saying.as_ref().is_some_and(|saying| saying.text.trim() == text.trim())
    }

    /// The words of the turn that is at work, as the person said them.
    pub(super) fn sent_words(&self) -> Option<&str> {
        self.saying.as_ref().map(|saying| saying.text.as_str())
    }

    /// Whether the agent said or did anything in the turn that is at work, in a session that the Thread holds (a word, a thought, a call, a plan, a question): a turn that ends well and has not is one that the
    /// agent answered with nothing.
    pub(super) fn did_something(&self) -> bool {
        self.did_here
    }
}

/// The whole seconds that are left of `span`, a part of a second counting for one.
fn seconds_up(span: Duration) -> u64 {
    span.as_secs() + u64::from(span.subsec_nanos() > 0)
}

/// What the agent sends that says it has said or done something. What only says how things are (a setting, the commands it has, a count of
/// tokens, a title) is not; an answer to what the engine asked is not; and everything else is, also what this table does not know, because
/// not to know it makes the turn not be sent again, which is the safe side.
pub(super) fn is_work(message: &Message) -> bool {
    let Message::Notice { method, params } = message else {
        return !matches!(message, Message::Response { .. });
    };
    // Only learn_retry can attribute this notice to the current vendor and session.
    if method == super::reconnect::RETRY {
        return false;
    }
    if method != "session/update" {
        return true;
    }
    let kind = params.get("update").and_then(|update| update.get("sessionUpdate")).and_then(Value::as_str);
    !matches!(
        kind,
        Some("config_option_update" | "current_mode_update" | "available_commands_update" | "usage_update" | "session_info_update")
    )
}

impl receipt::Loss {
    fn warning(self) -> String {
        match self {
            Self::Partial => tr!("The reply may be incomplete. Check this Thread before sending again.").to_string(),
            Self::Unknown => format!("{}. {}", tr!("Message may not have arrived"), tr!("Look in its Thread before sending this again")),
        }
    }
}

impl Engine {
    /// Makes this engine send a turn that failed in a way that may pass again by itself, when `by` says it is on (asked at each failure), at
    /// the pace that a test asks for in its environment (`Pace::of_env`).
    pub fn tries_again_by(&mut self, by: fn() -> bool, pace_word: Option<&str>) {
        self.again.by = Some(by);
        self.again.pace = Pace::of_env(pace_word);
    }

    /// Notes that the agent said or did something in the turn, so that it is not sent again (a word, a thought, a call of a tool, a plan, a
    /// question; what is done in a child's session too).
    pub(super) fn note_what_agent_did(&mut self, message: &Message) {
        if !matches!(self.phase, Phase::Turn(_)) || !is_work(message) {
            return;
        }
        // A request can be handled without a card. Tool execution can also
        // arrive during backoff, after the original refusal was classified.
        if matches!(message, Message::Request { .. })
            || matches!(message, Message::Notice { method, params } if method == "session/update"
                && matches!(params["update"]["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update")))
        {
            self.again.receipt.interaction();
        }
        // What comes after the adapter's last word that its tries are over is what the tries were for (`failed.rs`, b739).
        self.adapter.tries_over = false;
        // What is said of a session that the Thread does not hold is left out of it: it shows that the agent is alive, and the turn is not sent again, but the Thread has nothing of it to show as an answer.
        if !matches!(message, Message::Notice { method, params } if method == "session/update" && self.is_of_unheld_session(params)) {
            self.again.did_here = true;
        }
        if self.again.did {
            return;
        }
        self.again.did = true;
        // A window that comes late is not told of tries that the agent has gone on after.
        self.chat.retrying = None;
    }

    /// Reject stale chunks before they reach either steering or the transcript.
    /// Helpers have their own turn ids even on the parent session.
    pub(super) fn accepts_chunk(&mut self, params: &Value, update: &Value) -> bool {
        if child::parent_of(update).is_some()
            || child::helper_session_of(update).is_some() || child::is_claude_helper_step(update)
        {
            return true;
        }
        let sources = [Some(params), Some(update), update.get("_meta")];
        let active = self.agent_turn_id.as_deref().filter(|_| matches!(self.phase, Phase::Turn(_)));
        let replay = self.replaying;
        self.again.reply_turns.accepts(
            self.session.as_deref(),
            active,
            replay,
            sources.into_iter().flatten().map(|source| (
                source.get("sessionId").map(Value::as_str),
                source.get("turnId").map(Value::as_str),
            )),
        )
    }

    pub(super) fn reset_reply_turns(&mut self) {
        self.again.reply_turns = Default::default();
    }

    // Only the transcript can confirm that this frame actually produced words.
    pub(super) fn current_reply_source(&self, params: &Value, update: &Value) -> bool {
        if self.again.receipt.visible() || !matches!(self.phase, Phase::Turn(_))
            || self.again.saying.is_none() || self.again.waiting.is_some()
            || self.compacting || self.is_replaying() || text(update, "sessionUpdate") != Some("agent_message_chunk")
            || child::parent_of(update).is_some() || child::helper_session_of(update).is_some()
            || child::is_claude_helper_step(update)
        {
            return false;
        }
        let Some(session) = self.session.as_deref() else { return false };
        if text(params, "sessionId") != Some(session) {
            return false;
        }
        let Some(content) = update.get("content") else { return false };
        if text(content, "type") != Some("text") || text(content, "text").is_none_or(|words| words.trim().is_empty()) {
            return false;
        }
        [Some(params), Some(update), update.get("_meta")].into_iter().flatten().all(|source| {
            source.get("role").is_none_or(|role| role.as_str() == Some("assistant"))
        })
    }

    pub(super) fn warn_uncertain(&mut self, out: &mut Vec<Out>) {
        let Some(loss) = self.again.receipt.loss() else { return };
        let text = loss.warning();
        let shown = self.look.red(&format!("  {text}"));
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text, bad: true });
    }

    /// What the agent answered to the turn. The answer is given back where the turn is over, and kept where the turn is to be sent
    /// again: a wait begins, which the window is told, and nothing of the turn ends (no footer, no card, no next message).
    pub(super) fn try_again(&mut self, result: Result<Value, Failure>, out: &mut Vec<Out>) -> Option<Result<Value, Failure>> {
        // A second reply for the same id cannot authorize another charge.
        // Ignore repeated refusals, but a conflicting acknowledgement or
        // evidence of delivery invalidates the scheduled resend. Do not treat
        // the conflict as success either: that would release the next draft.
        if let Some(wait) = &self.again.waiting {
            let duplicate = result.as_ref().is_err_and(|failure| {
                failure.code == wait.failure.code && failure.message == wait.failure.message && failure.data == wait.failure.data
            });
            if !duplicate {
                self.warn_uncertain(out);
                self.end_wait(out);
            }
            return None;
        }
        if self.cancelling.is_none() && result.as_ref().is_err_and(|failure| {
            self.again.provider_waited || self.again.receipt.blocks_replay() || response_lost(failure)
        }) {
            self.warn_uncertain(out);
            self.again.finish();
            return Some(result);
        }
        if self.replay_blocked() || self.again.receipt.exhausted() {
            self.again.finish();
            return Some(result);
        }
        // An agent that is at work on a turn of its own refuses the message and takes nothing of it (omp's `session_busy`, b849): it is sent again after a
        // short pause, quietly, whatever the setting for a failed turn says. It is no failure of the service, so the table below knows nothing of it.
        let result = match result {
            Err(failure) if self.waits_out_busy(&failure) => {
                self.again.busy_tried += 1;
                let attempt = self.again.busy_tried;
                let pause = if is_active_prompt(&failure) { ACTIVE_PROMPT_WAIT } else { BUSY_WAIT };
                self.again.waiting = Some(Wait { until: Some(self.now + pause), failure, told: 0, attempt, busy: true });
                return None;
            }
            other => other,
        };
        let failure = match result {
            Err(failure)
                if self.chat.on && self.again.saying.is_some() && self.again.pace != Pace::Off && self.again.by.is_some_and(|on| on()) =>
            {
                failure
            }
            other => {
                self.again.finish();
                return Some(other);
            }
        };
        let facts = Facts {
            agent: self.vendor().map(|vendor| vendor.id),
            failure: &failure,
            cause: self.cause_of(&failure),
            did_something: self.again.did,
            stopped: self.cancelling.is_some(),
            tried: self.again.tried,
        };
        let Verdict::Retry(after) = decide(&facts) else {
            self.again.finish();
            return Some(Err(failure));
        };
        let why = match (facts.cause, kind_of(facts.agent, &failure)) {
            (Some(FailureCause::ConnectionLost), _) | (None, Some(Kind::Connection)) => "the connection failed",
            _ => "the service failed",
        };
        let attempt = self.again.tried + 1;
        let (until, told) = match self.again.pace {
            // The wait is the table's moved by the session: Threads of one agent that met one overload together are not all back at the service at the same moment. A part of a second is
            // told as a second, as the count down does (`again_tick`), so that the first tick has nothing new to say.
            Pace::Real => {
                let after = spread(after, self.again.tried, seed_of(self.session.as_deref().unwrap_or_default()));
                (Some(self.now + after), seconds_up(after))
            }
            Pace::Each(each) => (Some(self.now + each), seconds_up(each).max(1)),
            // (`Off` never gets here: a turn is not waited for where the retry is off, as the guard above says.)
            Pace::Held | Pace::Off => (None, after.as_secs()),
        };
        self.again.waiting = Some(Wait { until, failure, told, attempt, busy: false });
        let of = self.again.limit();
        self.window(out, chat::Event::Retrying { attempt, of, left: Some(told) });
        let shown = self.look.dim(&format!("  {why}; trying again in {} ({attempt} of {of}), Ctrl-C stops", crate::elapsed::span_fine(told)));
        self.note(out, &shown);
        None
    }

    /// Whether this refusal for being busy is waited out and the message sent again: the engine has the message to send, it is a Thread, the person
    /// has not asked to stop, the agent has said or done nothing since this send (a message that it began on is never sent twice), and the pauses of the
    /// busy agent are not used up. A refusal that says a prompt is active (`is_active_prompt`) is waited out whatever the agent said meanwhile, for what it said is the turn of its own that made it refuse.
    fn waits_out_busy(&self, failure: &Failure) -> bool {
        // The turn that OpenCode 2 began by itself says its words while the message is refused, and those are no answer to the message: they do not hold the wait back, and the tries are many.
        let active = is_active_prompt(failure);
        self.chat.on
            && self.again.saying.is_some()
            && self.cancelling.is_none()
            && (active || !self.again.did)
            && self.again.busy_tried < if active { ACTIVE_PROMPT_TRIES } else { BUSY_TRIES }
            && is_busy_refusal(failure)
    }

    /// Check again at dispatch because turn metadata can arrive after the error.
    fn replay_blocked(&self) -> bool {
        self.agent_turn_id.is_some() || self.again.receipt.blocks_replay() || self.again.provider_waited || self.adapter.tries_over || self.cancelling.is_some()
    }

    /// Time passes: a wait tells a window how long is left when the whole seconds change, and the turn is sent again when it is over.
    pub(super) fn again_tick(&mut self, out: &mut Vec<Out>) {
        if self.again.waiting.is_some() && self.replay_blocked() {
            if (self.again.provider_waited || self.again.receipt.blocks_replay()) && self.cancelling.is_none() {
                self.warn_uncertain(out);
            }
            return self.end_wait(out);
        }
        let of = self.again.limit();
        let Some(wait) = self.again.waiting.as_mut() else { return };
        let Some(until) = wait.until else { return };
        if self.now < until {
            let left = seconds_up(until - self.now);
            if left != wait.told && !wait.busy {
                wait.told = left;
                let event = chat::Event::Retrying { attempt: wait.attempt, of, left: Some(left) };
                self.window(out, event);
            }
            return;
        }
        let (attempt, busy) = (wait.attempt, wait.busy);
        // The agent did something while it waited: it is alive, and what it has said is not a failure to ask again after. The pause of a busy agent is the
        // other way round: what it says meanwhile is the turn of its own that made it busy, and the message goes all the same.
        if !busy && (self.again.did || !self.again.by.is_some_and(|on| on())) {
            return self.end_wait(out);
        }
        // Keep the original refusal until we know the destination still matches.
        // Ending the turn through the normal failure path also holds its follow-ups.
        let Some((session, content)) = self.retry_prompt() else {
            return self.end_wait(out);
        };
        self.again.waiting = None;
        self.send_again(attempt, busy, session, content, out);
    }

    /// Sends the message of the turn once more, as it was, as a new request of the same turn: no row is added, `Started` is not told (it
    /// would take the next message out of the queue), and the files were kept at the start of the turn (`keep_start`) and are not kept again.
    fn send_again(&mut self, attempt: u32, busy: bool, session: String, content: Value, out: &mut Vec<Out>) {
        // The tries of the table are `tried`; the pauses of a busy agent are `busy_tried` (counted at the refusal) and tell no window anything.
        if !busy {
            self.again.tried = attempt;
        }
        self.again.receipt.resent();
        self.again.did = false;
        self.again.did_here = false;
        let id = self.next_id();
        self.enter(Phase::Turn(id));
        self.agent_turn_id = None;
        if !busy {
            self.window(out, chat::Event::Retrying { attempt, of: self.again.limit(), left: None });
        }
        self.own_log_sent();
        out.push(Out::Agent(request(id, "session/prompt", json!({"sessionId": session, "prompt": content}))));
    }

    /// The wait ends and the turn ends as it would have ended without it: with the last failure, as today's card says it.
    fn end_wait(&mut self, out: &mut Vec<Out>) {
        let Some(wait) = self.again.waiting.take() else { return };
        self.again.finish();
        self.turn_ended(Err(wait.failure), out);
    }

    /// A Stop (the button, the line's own, a key) while a failed turn waits: the wait ends, and what waited for its turn is given back to the
    /// field, as a Stop of a turn that runs does.
    pub(super) fn stop_waiting(&mut self, drop_waiting: bool, out: &mut Vec<Out>) {
        let dropped = if drop_waiting { self.drop_queue_to_composer(out) } else { 0 };
        self.end_wait(out);
        self.dropped_note(dropped, out);
    }

    /// A message that is sent while a failed turn waits ends the wait, and so goes before the try that was to come. What was queued before it
    /// keeps its place: it is the next in line when the turn ends.
    pub(super) fn stop_waiting_for_message(&mut self, out: &mut Vec<Out>) {
        self.end_wait(out);
    }
}

/// What the tests of `acp::tests::retry_turns` ask of an engine, which they cannot read from where they are.
#[cfg(test)]
impl Engine {
    /// Whether a failed turn waits to be sent again.
    pub fn waits_to_retry(&self) -> bool {
        self.again.waiting.is_some()
    }

    /// Whether nothing is at work.
    pub fn is_at_rest(&self) -> bool {
        self.phase == Phase::Idle
    }

    /// The words of the messages that wait for their turn, in order.
    pub fn queued_words(&self) -> Vec<String> {
        self.queue.iter().map(|saying| saying.text.clone()).collect()
    }
}

#[cfg(test)]
mod edge_block_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(code: i64, message: &str, details: Option<&str>) -> Failure {
        Failure { code, message: message.to_string(), data: details.map(|details| json!({"details": details})) }
    }

    fn facts(failure: &Failure) -> Facts<'_> {
        Facts { agent: None, failure, cause: None, did_something: false, stopped: false, tried: 0 }
    }

    fn verdict(message: &str) -> Verdict {
        decide(&facts(&failure(INTERNAL_ERROR, message, None)))
    }

    const EIGHT: Verdict = Verdict::Retry(Duration::from_secs(8));

    #[test]
    fn a_kind_that_the_agent_said_is_read_before_the_words() {
        let timed_out = failure(INTERNAL_ERROR, "Request timed out", None);
        for (cause, want) in [
            (FailureCause::ServiceBusy, EIGHT),
            (FailureCause::ConnectionLost, EIGHT),
            (FailureCause::SignedOut, Verdict::Never(Why::SignedOut)),
            (FailureCause::RateLimit, Verdict::Never(Why::Limit)),
            (FailureCause::PlanLimit, Verdict::Never(Why::Limit)),
            (FailureCause::ModelGone, Verdict::Never(Why::ModelGone)),
            (FailureCause::BadRequest, Verdict::Never(Why::BadRequest)),
        ] {
            assert_eq!(decide(&Facts { cause: Some(cause), ..facts(&timed_out) }), want, "{cause:?}");
        }
        // Where the words say the opposite, the kind is what counts.
        let overloaded = failure(INTERNAL_ERROR, "529 overloaded_error: Overloaded", None);
        assert_eq!(decide(&Facts { cause: Some(FailureCause::RateLimit), ..facts(&overloaded) }), Verdict::Never(Why::Limit));
        let limit = failure(INTERNAL_ERROR, "429 rate limit reached", None);
        assert_eq!(decide(&Facts { cause: Some(FailureCause::ServiceBusy), ..facts(&limit) }), EIGHT);
    }

    #[test]
    fn refusal_cannot_mask_another_diagnostic() {
        for data in [
            json!({"codex_error_info":{"response_stream_disconnected":{"http_status_code":null}}}),
            json!({"codex_error_info":"response_stream_disconnected"}),
            json!({"details":"busy","message":"connection reset after write"}),
            json!({"details":null,"message":"response lost"}),
            json!({"additional_details":"stream disconnected before completion"}),
            json!({"additionalDetails":"connection closed before response"}),
            json!({"codexErrorInfo":{"responseStreamDisconnected":{}}}),
        ] {
            let error = Failure { code: SESSION_BUSY, message: "busy: 503 Service Unavailable".into(), data: Some(data) };
            assert!(!is_busy_refusal(&error));
            let lost = Facts { cause: Some(FailureCause::ConnectionLost), ..facts(&error) };
            assert!(matches!(decide(&lost), Verdict::Never(_)));
        }
    }

    #[test]
    fn expiry_and_response_loss_override_a_generic_transport_hint() {
        let offline = failure(INTERNAL_ERROR, "fetch failed", None);
        let lost = Facts { cause: Some(FailureCause::ConnectionLost), ..facts(&offline) };
        assert_eq!(decide(&lost), EIGHT);
        let expired = failure(INTERNAL_ERROR, "token_expired: fetch failed", None);
        assert_eq!(decide(&Facts { failure: &expired, ..lost }), Verdict::Never(Why::SignedOut));
        for info in [json!("responseStreamDisconnected"), json!({"responseStreamDisconnected":{"httpStatusCode":null}})] {
            let dropped = Failure { code: INTERNAL_ERROR, message: "fetch failed".into(), data: Some(json!({"codexErrorInfo":info})) };
            assert_eq!(decide(&Facts { failure: &dropped, ..lost }), Verdict::Never(Why::Unknown));
        }
    }

    #[test]
    fn a_kind_does_not_undo_what_comes_before_it() {
        let said = failure(INTERNAL_ERROR, "anything", None);
        let overloaded = Facts { cause: Some(FailureCause::ServiceBusy), ..facts(&said) };
        assert_eq!(decide(&Facts { stopped: true, ..overloaded }), Verdict::Never(Why::Stopped));
        assert_eq!(decide(&Facts { did_something: true, ..overloaded }), Verdict::Never(Why::Did));
        assert_eq!(decide(&Facts { tried: TRIES, ..overloaded }), Verdict::Never(Why::TriesUsed));
        assert_eq!(decide(&Facts { tried: 2, ..overloaded }), Verdict::Retry(WAITS[2]));
    }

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
            let file = crate::testkit::tree::root().join(row.seen);
            let source = std::fs::read_to_string(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
            assert!(source.contains(row.sample), "{:?} is not in {}", row.sample, row.seen);
        }
    }

    /// What a client that runs on a PC says when the connection to the service drops, does not come, or is refused: the line of a Rust client (the error of `reqwest` with the system's words after it),
    /// of Go and of .NET, in English and in the language of the PC (German here; the number of the error is the one word that stays in every language).
    const WINDOWS_LINES: [&str; 8] = [
        "error sending request for url (https://api.anthropic.com/v1/messages): client error (SendRequest): connection error: An existing connection was forcibly closed by the remote host. (os error 10054)",
        "error sending request for url (https://api.anthropic.com/v1/messages): client error (SendRequest): connection error: Eine vorhandene Verbindung wurde vom Remotehost geschlossen. (os error 10054)",
        "error sending request for url (https://api.anthropic.com/v1/messages): client error (Connect): tcp connect error: A connection attempt failed because the connected party did not properly respond after a period of time, or established connection failed because connected host has failed to respond. (os error 10060)",
        "error sending request for url (https://api.anthropic.com/v1/messages): client error (Connect): tcp connect error: Ein Verbindungsversuch ist fehlgeschlagen, da die Gegenstelle nach einer bestimmten Zeitspanne nicht richtig reagiert hat, oder die hergestellte Verbindung war fehlerhaft, da der verbundene Host nicht reagiert hat. (os error 10060)",
        "error sending request for url (http://127.0.0.1:11434/api/chat): client error (Connect): tcp connect error: No connection could be made because the target machine actively refused it. (os error 10061)",
        "error sending request for url (http://127.0.0.1:11434/api/chat): client error (Connect): tcp connect error: Es konnte keine Verbindung hergestellt werden, da der Zielcomputer die Verbindung verweigerte. (os error 10061)",
        "Post \"https://api.anthropic.com/v1/messages\": read tcp 192.168.1.5:50123->160.79.104.10:443: wsarecv: An existing connection was forcibly closed by the remote host.",
        "System.Net.Http.HttpRequestException: An error occurred while sending the request. ---> System.IO.IOException: Unable to read data from the transport connection: An existing connection was forcibly closed by the remote host. ---> System.Net.Sockets.SocketException (10054): An existing connection was forcibly closed by the remote host.",
    ];

    #[test]
    fn a_connection_that_windows_drops_or_refuses_is_asked_again_by_the_words_of_its_system_and_by_the_number_of_its_error() {
        for line in WINDOWS_LINES {
            assert_eq!(verdict(line), EIGHT, "{line}");
            assert_eq!(kind_of(None, &failure(INTERNAL_ERROR, line, None)), Some(Kind::Connection), "{line}");
        }
        // The number is read where the system says it as an error (`os error N`), and nowhere that it is only a number: a port is no failure of the connection.
        assert_eq!(verdict("the server listens on port 10054 and is up"), Verdict::Never(Why::Unknown));
        // A word of the table that stands beside a limit is still a limit, which is the person's to lift, as it is for every row.
        assert_eq!(verdict("429 rate limit reached: a connection attempt failed (os error 10060)"), Verdict::Never(Why::Limit));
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
        // A key that is not there at all (dsh, a home with none): sending the message again finds the same empty home.
        never(INTERNAL_ERROR, "Internal error: turn failed: llm-deepseek: no API key for provider route \"deepseek-official\"; store DEEPSEEK_API_KEY", Why::SignedOut);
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
    fn a_key_that_is_not_there_is_a_sign_in_only_in_the_whole_sentences_of_the_agents_that_say_it_so() {
        // The two agents of the table that word a missing key with nothing else that says sign in: dsh's router with no key for its route, and Gemini CLI with none set.
        for said in [
            "Internal error: turn failed: llm-deepseek: no API key for provider route \"deepseek-official\"; store DEEPSEEK_API_KEY",
            "Gemini API key is missing or not configured.",
        ] {
            assert_eq!(verdict(said), Verdict::Never(Why::SignedOut), "{said}");
        }
        // The same few words from another agent or a tool are another problem: they are no sign-in, and the failure is not given one (it is the person's to read).
        for said in ["Error: no API key", "Internal error: the search tool has no API key set", "missing API key for the weather tool"] {
            assert_ne!(verdict(said), Verdict::Never(Why::SignedOut), "{said}");
        }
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
        // A truncated diagnostic can hide delivery evidence after a retryable prefix.
        for tail in ["", " rate limit", " response lost"] {
            let long = format!("fetch failed {}{tail}", "a".repeat(1 << 20));
            assert_eq!(verdict(&long), Verdict::Never(Why::Unknown));
        }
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
        assert_eq!(decide(&facts(&early)), Verdict::Never(Why::Unknown));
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

    fn refusal(code: i64, message: &str, data: Option<Value>) -> Failure {
        Failure { code, message: message.to_string(), data }
    }

    #[test]
    fn a_refusal_for_being_busy_is_known_by_the_reason_that_omps_adapter_gives_or_by_its_code_and_its_word() {
        // The reason that omp's adapter puts in the data, whatever the code is.
        let reason = Some(json!({"reason": "session_busy", "hint": "steer|followUp|wait"}));
        assert!(is_busy_refusal(&refusal(-32003, "Agent is busy", reason.clone())));
        assert!(is_busy_refusal(&refusal(INTERNAL_ERROR, "anything at all", reason)));
        // The code with the word, where the adapter put no data.
        assert!(is_busy_refusal(&refusal(-32003, "Session is BUSY: a turn is running", None)));
        // What is none of these: the code alone, the word alone under another code, another reason, a word that holds the letters of it.
        assert!(!is_busy_refusal(&refusal(-32003, "Resource unavailable", None)), "the code alone is no busy session");
        assert!(!is_busy_refusal(&refusal(INTERNAL_ERROR, "the agent is busy", None)), "the word alone, under another code, is not either");
        assert!(!is_busy_refusal(&refusal(-32003, "Permission denied", Some(json!({"reason": "permissions"})))));
        assert!(!is_busy_refusal(&refusal(-32003, "busybody", None)), "a word is a word and not the letters inside another");
    }

    #[test]
    fn the_pause_of_a_busy_agent_is_short_and_a_busy_refusal_is_no_failure_of_the_table() {
        // The table does not know it: a refusal for being busy is no failure of the service, so no wait of 8, 16 or 32 seconds is for it.
        assert_eq!(verdict("Agent is busy: a turn is still running"), Verdict::Never(Why::Unknown));
        assert!(BUSY_WAIT < WAITS[0], "the pause is shorter than the shortest wait of the table");
        assert_eq!(BUSY_TRIES, 3);
    }

    #[test]
    fn a_refusal_that_says_a_prompt_is_active_is_a_busy_agent_that_is_waited_for_longer_and_one_that_says_a_writer_is_not() {
        // OpenCode 2 with a turn of its own at work (2.4.4).
        let theirs = refusal(INTERNAL_ERROR, "Internal error: Session already has an active ACP prompt: ses_dbecc99c4ffesSJ8VPQ1uagp0E", Some(json!({"service": "session"})));
        assert!(is_active_prompt(&theirs));
        assert!(is_busy_refusal(&theirs), "if the tries run out, the person is told that the agent is busy");
        // Codex's refusal of a second client has the word `active` too and is no turn of the agent's own: the table decides it, as it did.
        let writer = refusal(INTERNAL_ERROR, "Invalid request: This Codex session is in use by another Codex client. (thread x already has an active writer)", None);
        assert!(!is_active_prompt(&writer) && !is_busy_refusal(&writer));
        // The same words under another code are not the agent's own.
        assert!(!is_active_prompt(&refusal(-32003, "Session already has an active ACP prompt", None)));
        assert!(ACTIVE_PROMPT_WAIT > BUSY_WAIT && u64::from(ACTIVE_PROMPT_TRIES) * ACTIVE_PROMPT_WAIT.as_secs() >= 60, "a turn of its own that takes a minute is waited for");
    }
}

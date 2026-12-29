//! The line of a failure, for every shape that an agent's error comes in.
//!
//! The words of a failed turn are whatever the agent, its provider, the library under it or the network said: a body of JSON with its message under
//! `error.message`, `message`, `detail` or `errors[0].message`, a body that is a string inside the text, a status of HTTP in one of its spellings
//! (`HTTP 402`, `status: 402`, `API Error: 402`, `402 Payment Required`), a word of a socket (`ECONNRESET`), the name of a kind (`overloaded_error`)
//! or one sentence. A person is told the same way for all of them: one calm sentence of ours that says what happened, the one button that mends it,
//! and what was said, whole, behind `more`. What decides is the FORM of the text, and never one agent's or one provider's words:
//!
//! 1. `parts_of` takes the text apart by form: the bodies of JSON in it, the kind names (the values of `type`, `code`, `status`, `reason`, and every
//!    word with an underscore in it), the status, and the words.
//! 2. `ROWS` is the table of what a cause is made of: a class of status, kind names, phrases. The first row that a text is in says its cause. A word list
//!    is a row of this table and says what it stands for; the tests set a neighbour of the same family beside it, which it does not catch.
//! 3. `Cause::line` and `Cause::action` are the sentence of a cause and the one button that mends it. A text that no row catches says `say::STOPPED`
//!    and nothing else on the line: half of what was said, or its code, or the id of a request does not stand in a Thread.
//!
//! Where the sentence is the engine's own (`Cause::Told`: a turn that ran out of tries, a Thread that stopped before it was up) the line is that
//! sentence as it was written, for it is a channel and not a shape: it is one row of the table too. So are the other words that are known by where they come from: a start that
//! the engine gave up on (`DidNotStart`), a refusal of the agent's provider that its own log said (`ProviderRefused`, the only cause with a second way out, `Cause::also`), and the
//! note of a card about the silence of its agent (`SilentNote`). They are the first rows, and `tell` has no branch of its own in front of the table (b2216).

use super::{Action, LimitKind, MOST_LINE, capitalised, cut_at_word, is_in_use, is_session_gone, words};
use crate::vendors::VendorId;
use serde_json::Value;

/// The lines of the causes that the window had no sentence for before, and the button of a Thread that is too long: a line is what happened, in
/// sentence case and with no full stop; a button says what to do.
pub mod say {
    pub const STOPPED: &str = tr_const!("The agent stopped with an error");
    pub const REQUEST_REFUSED: &str = tr_const!("The request was refused");
    pub const TOO_LONG: &str = tr_const!("The messages are too long for this model");
    pub const NO_ACCESS: &str = tr_const!("This account has no access to the model");
    pub const TIMED_OUT: &str = tr_const!("The service did not answer in time");
    pub const NO_ANSWER: &str = tr_const!("The agent did not answer in time");
    pub const NO_ADDRESS: &str = tr_const!("The address of the service was not found");
    pub const NOT_VERIFIED: &str = tr_const!("The certificate of the service was not accepted");
    pub const REGION: &str = tr_const!("The service is not available from this country or network");
    pub const ACCOUNT_REFUSED: &str = tr_const!("Google no longer supports Gemini CLI for a personal account. A Gemini API key, Vertex AI or Antigravity still works");
    pub const PROXY_SIGN_IN: &str = tr_const!("The proxy on your network wants a sign-in first");
    pub const PROXY_BLOCKED: &str = tr_const!("The proxy on your network blocked the connection");
    pub const DISK_FULL: &str = tr_const!("The disk is full");
    pub const FREE_SPACE: &str = tr_const!("Free some space, then try again");
    pub const NO_ALLOWED_MODEL: &str = tr_const!("The agent has no model it may use");
    pub const OPEN_ITS_SCREEN: &str = tr_const!("Open its own screen to pick one or sign in");
    pub const NEW_THREAD: &str = tr_const!("New Thread");
    pub const NEW_THREAD_WITH_SUMMARY: &str = tr_const!("New Thread with summary");
    pub const OUT_OF_DATE: &str = tr_const!("The certificate has expired or is not yet valid");
    pub const CHECK_CLOCK: &str = tr_const!("Check the date and time of this Mac in System Settings, General, Date & Time");
    pub const CHECK_CLOCK_THERE: &str = tr_const!("Check the date and time of the computer this Thread runs on");
}

/// How much of a text is read: what comes after this many bytes is not looked at.
const MOST_READ: usize = 4096;
/// How many `{` of a text are tried for the start of a body of JSON.
const MOST_BRACES: usize = 16;
/// How many bodies deep a body is read (a message that is JSON, a string that carries a body in a body).
const MOST_DEPTH: usize = 3;
/// How many items of a list are read (`errors[0]`, the details of an error).
const MOST_ITEMS: usize = 4;
/// How many chars long a kind name may be: a sentence that stands in `code` (`Some resource has been exhausted`) is no name.
const MOST_KIND: usize = 64;
/// How many bytes an id of a request is at least: a shorter run is a word.
const LEAST_ID: usize = 6;

/// Why a turn failed, as far as a person needs to know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The words say nothing that a person could use.
    NoReason,
    /// The engine's own sentence of a turn that gave up: it is the line as it was written.
    Told,
    /// The agent was given up on for taking too long to start (build240): the one sentence of the Thread for all of the engine's words of it, and what the agent printed is behind `more`.
    DidNotStart,
    /// The agent said nothing for as long as a session may take to open (`Engine::session_lapsed_words`): the Thread did not open because the agent never answered, and it did not stop, so the line says that and
    /// not that it stopped with an error. The engine's own words, with the time, are behind `more`.
    NoAnswer,
    /// The agent's provider refused the request, and the agent said so only in its own log, which the engine read (`acp::engine::own_log`, `fix182`, b721). The sentence is the agent's own, written
    /// for a person (OpenCode's says to subscribe, with the link): it is the line as it stands, with the engine's lead-in that says whose it is. It is no limit of an account of ours to switch,
    /// and the same message would be refused again, so what is offered is another model and, beside it, the agent that a Thread can go on with (`also`).
    ProviderRefused,
    /// The agent's provider does not take this kind of account in this program, and said so in its own words (Google, on Gemini CLI: `This client is no longer supported for Gemini Code Assist for
    /// individuals`, under the code of a want of sign-in). The person IS signed in, so it is no `SignedOut` and no `SigningInFailed`, and the same message is refused again, so no model, account or
    /// sign in gets round it: the line says what happened and what still works, and the words as the provider said them are behind `more`.
    AccountRefused,
    /// A card of an agent has a note of its own silence (`silent_start_note`: OpenCode with no provider says nothing, not even an error): it is written for a person, and its first sentence is the line.
    SilentNote,
    /// The agent refused to answer, and said no more.
    Declined,
    /// The model is not to be had by this account (it is not there, or not on its plan).
    NoModel,
    /// The agent has no model at all that this account may use (`No allowed model available`, Devin's own answer to a new session when what it signs in with lists none, and `No models are
    /// available`, OpenCode's when no provider is set up and its own free ones are switched off), and none was asked for by name here: there is no other model of ours to switch to, and what
    /// mends it is the agent's own screen, where a model is picked or the sign-in is done.
    NoAllowedModel,
    /// A rate limit or a plan limit: `limit_kind` says which, and the accounts read when it lifts.
    Limit,
    /// The provider's account behind the model has nothing left.
    NoBalance,
    /// A sign in that was tried and did not work.
    SigningInFailed,
    /// A proxy between the agent and its provider wants a sign in of its own (`407 Proxy Authentication Required`, b3383): it is not the agent's sign in, which is what `SignedOut` would offer.
    /// The proxy is signed in to outside, in a browser, and then the same message goes again.
    ProxySignIn,
    /// A proxy between the agent and its provider would not open the connection that the agent asked for (a `CONNECT` that it blocked, b3383): the account is not refused, and no other model is a way round it.
    ProxyBlocked,
    /// Nothing is signed in, or what was has run out.
    SignedOut,
    /// The service does not serve the country or the network that the request came from (`Country, region, or territory not supported`): the account is not refused, and no other model or
    /// sign in gets round it. It is told apart from `NoAccess`, for it is said as a 403 too and read as an account that may not use the model.
    Region,
    /// The account may not use it.
    NoAccess,
    /// What was asked is longer than the model takes.
    TooLong,
    /// The disk has no room left to write on (b3386): what the agent could not write is not lost for good, and what mends it is room, which is the person's to make. The line says both.
    DiskFull,
    /// Another program has the session open.
    InUse,
    /// The agent no longer has the session.
    SessionGone,
    /// The agent could not load the session.
    NotLoaded,
    /// The service did not answer in time.
    TimedOut,
    /// The name of the service has no address.
    NoAddress,
    /// The certificate or the key of the other end was not accepted.
    NotVerified,
    /// The connection was lost.
    Lost,
    /// The service is overloaded or has a fault of its own.
    Busy,
    /// The request was refused as it was made.
    Refused,
    /// No row says what it is.
    Unknown,
}

impl Cause {
    /// The one sentence of this cause. `parts` is the text, for the causes whose sentence is the text's (`Told`).
    pub fn line(self, parts: &Parts) -> String {
        let line = match self {
            Cause::NoReason => tr!(words::NO_REASON).to_string(),
            Cause::Told => own_line(parts),
            Cause::DidNotStart => tr!(words::DID_NOT_START).to_string(),
            Cause::NoAnswer => tr!(say::NO_ANSWER).to_string(),
            // The agent's own sentence runs on, and is cut where its own limit says (`MOST_PROVIDER_LINE`), not at the one line of the others.
            Cause::ProviderRefused => return super::provider_line(&parts.whole),
            // Two sentences, what happened and what still works: wider than one line of the others, as a provider's own sentence is (it wraps in the card).
            Cause::AccountRefused => return tr!(say::ACCOUNT_REFUSED).to_string(),
            Cause::SilentNote => silent_note_line(&parts.whole).unwrap_or_default(),
            Cause::Declined => tr!(words::REFUSED).to_string(),
            Cause::NoModel => tr!(words::MODEL_NOT_AVAILABLE).to_string(),
            Cause::NoAllowedModel => crate::io_words::with_next(tr!(say::NO_ALLOWED_MODEL), tr!(say::OPEN_ITS_SCREEN)),
            Cause::Limit => limit_line(parts, None),
            Cause::NoBalance => tr!(words::NO_BALANCE).to_string(),
            Cause::SigningInFailed => tr!(words::SIGN_IN_FAILED).to_string(),
            Cause::ProxySignIn => tr!(say::PROXY_SIGN_IN).to_string(),
            Cause::ProxyBlocked => tr!(say::PROXY_BLOCKED).to_string(),
            Cause::SignedOut => tr!(words::NOT_SIGNED_IN).to_string(),
            Cause::Region => tr!(say::REGION).to_string(),
            Cause::NoAccess => tr!(say::NO_ACCESS).to_string(),
            Cause::TooLong => tr!(say::TOO_LONG).to_string(),
            Cause::DiskFull => crate::io_words::with_next(tr!(say::DISK_FULL), tr!(say::FREE_SPACE)),
            Cause::InUse => tr!(words::IN_USE).to_string(),
            Cause::SessionGone => tr!(words::SESSION_GONE).to_string(),
            Cause::NotLoaded => tr!(words::NOT_LOADED).to_string(),
            Cause::TimedOut => tr!(say::TIMED_OUT).to_string(),
            Cause::NoAddress => tr!(say::NO_ADDRESS).to_string(),
            Cause::NotVerified => tr!(say::NOT_VERIFIED).to_string(),
            Cause::Lost => tr!(words::CONNECTION_LOST).to_string(),
            Cause::Busy => tr!(words::SERVICE_BUSY).to_string(),
            Cause::Refused => tr!(say::REQUEST_REFUSED).to_string(),
            Cause::Unknown => tr!(say::STOPPED).to_string(),
        };
        cut_at_word(&line, MOST_LINE)
    }

    /// The one thing that mends this cause, as the button of its line.
    pub fn action(self) -> Action {
        match self {
            Cause::NoModel | Cause::NoBalance | Cause::NoAccess | Cause::ProviderRefused => Action::SwitchModel,
            Cause::SigningInFailed | Cause::SignedOut | Cause::NoAllowedModel => Action::SignIn,
            Cause::TooLong => Action::NewThread,
            Cause::NoReason
            | Cause::Told
            | Cause::DidNotStart
            | Cause::NoAnswer
            | Cause::SilentNote
            | Cause::Declined
            | Cause::AccountRefused
            | Cause::Limit
            | Cause::ProxySignIn
            | Cause::ProxyBlocked
            | Cause::Region
            | Cause::DiskFull
            | Cause::InUse
            | Cause::SessionGone
            | Cause::NotLoaded
            | Cause::TimedOut
            | Cause::NoAddress
            | Cause::NotVerified
            | Cause::Lost
            | Cause::Busy
            | Cause::Refused
            | Cause::Unknown => Action::TryAgain,
        }
    }

    /// The second way out, beside the button, where a cause has one (`fix182`, b721): a refusal of the agent's provider is got round with another model (`action`) and with the agent that a Thread
    /// can go on with, where one is ready (`next_agent`). Every other cause has the one thing to do that it always had.
    pub fn also(self, next_agent: Option<VendorId>) -> Option<Action> {
        match self {
            Cause::ProviderRefused => next_agent.map(Action::ContinueWith),
            _ => None,
        }
    }
}

/// The text of a failure, taken apart by form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    /// What was said, as far as `MOST_READ`.
    pub whole: String,
    /// The kind names, in lower case: the values of `type`, `code`, `status` and `reason` of the bodies of JSON, and every word of the text that has an
    /// underscore in it (`rate_limit_exceeded`, `EAI_AGAIN`).
    pub kinds: Vec<String>,
    /// The status of HTTP: the one that a body gave, or else the one that stands in a form of a status (see `status_in`).
    pub status: Option<u16>,
    /// The words: the text and the messages of its bodies, in lower case, a space at each end and one between two words.
    heard: String,
}

impl Parts {
    /// Whether the words have the phrase: lower case words joined by `_`, whole words (`rate_limit` is in `Rate limit reached` and `rate-limit`, not
    /// in `corporate limits`). A phrase with `+` is of phrases that are all there (`model+not_found`).
    pub fn says(&self, phrase: &str) -> bool {
        phrase.split('+').filter(|part| !part.is_empty()).all(|part| self.heard.contains(&spoken(part)))
    }

    /// The text in lower case, as the checks of an engine's own words read it.
    fn lower(&self) -> String {
        self.whole.to_ascii_lowercase()
    }
}

/// `text` as the words a person says it in: lower case, every run of what is no letter or digit one space, the apostrophe gone (`doesn't` is
/// `doesnt`), and a space at both ends so that a phrase is looked for as whole words.
fn spoken(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push(' ');
    for ch in text.chars() {
        if matches!(ch, '\'' | '\u{2019}') {
            continue;
        }
        if ch.is_alphanumeric() || ch == '/' {
            out.extend(ch.to_lowercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// The text of a failure taken apart: its bodies of JSON, its kind names, its status and its words.
pub fn parts_of(said: &str) -> Parts {
    let whole = crate::graphemes::head_bytes(said.trim(), MOST_READ);
    let mut body = Body::default();
    read_bodies(whole, 0, &mut body);
    // What an id of a request is called, and the id, are bookkeeping and no words: the words that stand round them are not one phrase with them (`is invalid
    // (request_id: ...)` does not say `invalid request`), and a number in an id is no status.
    let bare = without_ids(whole);
    let mut kinds = body.kinds;
    kinds.extend(names_in(&bare));
    kinds.sort();
    kinds.dedup();
    let status = body.status.or_else(|| status_in(&bare));
    let heard = spoken(&without_ids(&format!("{whole} {}", body.messages.join(" "))));
    Parts { whole: whole.to_string(), kinds, status, heard }
}

// ---- the bodies of JSON

/// What the bodies of JSON in a text said of the error.
#[derive(Default)]
struct Body {
    messages: Vec<String>,
    kinds: Vec<String>,
    status: Option<u16>,
}

/// The keys under which a body has its message (`error.message`, `message`, `detail`, `errors[0].message`).
const MESSAGE_KEYS: &[&str] = &["message", "detail", "msg", "error_description", "description"];
/// The keys under which a body has the name of its kind or its code.
const KIND_KEYS: &[&str] = &["type", "code", "status", "reason", "error_code", "error_type", "kind"];
/// The keys under which a body has a status of HTTP as a number.
const STATUS_KEYS: &[&str] = &["status", "code", "status_code", "statuscode", "http_status", "httpstatus", "http_code"];

/// Reads every body of JSON that starts at a `{` of `text`, and, where the text carries its quotes escaped (a body inside a string), the text once
/// unescaped.
fn read_bodies(text: &str, depth: usize, body: &mut Body) {
    if depth > MOST_DEPTH {
        return;
    }
    let mut from = 0;
    for _ in 0..MOST_BRACES {
        let Some(at) = text[from..].find('{') else { break };
        let start = from + at;
        let mut values = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>();
        match values.next() {
            Some(Ok(value)) => {
                from = start + values.byte_offset().max(1);
                read_value(&value, depth, body);
            }
            _ => from = start + 1,
        }
    }
    if text.contains("\\\"") {
        read_bodies(&unescaped(text), depth + 1, body);
    }
}

/// `text` with the escapes of a string of JSON undone: `{\"error\":...}` is `{"error":...}`.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('n' | 't' | 'r') => out.push(' '),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn read_value(value: &Value, depth: usize, body: &mut Body) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                read_field(&key.to_ascii_lowercase(), field, depth, body);
            }
        }
        Value::Array(items) => {
            for item in items.iter().take(MOST_ITEMS) {
                read_value(item, depth, body);
            }
        }
        _ => {}
    }
}

fn read_field(key: &str, field: &Value, depth: usize, body: &mut Body) {
    match field {
        Value::String(text) => {
            if MESSAGE_KEYS.contains(&key) || key == "error" {
                body.messages.push(text.clone());
            }
            if KIND_KEYS.contains(&key) {
                if let Some(code) = status_of(text.trim()).filter(|_| body.status.is_none()) {
                    body.status = Some(code);
                }
                if let Some(kind) = kind_of(text) {
                    body.kinds.push(kind);
                }
            }
            // A body that is a string inside the body (`metadata.raw` of a router, a message that carries the provider's own body).
            if depth < MOST_DEPTH && text.trim_start().starts_with('{') {
                read_bodies(text, depth + 1, body);
            }
        }
        Value::Number(number) if STATUS_KEYS.contains(&key) => {
            let code = number.as_u64().and_then(|number| u16::try_from(number).ok()).filter(|code| is_status(*code));
            if body.status.is_none() {
                body.status = code;
            }
        }
        other => read_value(other, depth, body),
    }
}

/// `text` as the name of a kind (`Rate Limit-Reached` is `rate_limit_reached`), where it is one: a run of words short enough to be a name.
fn kind_of(text: &str) -> Option<String> {
    let name: String = text.trim().chars().map(|ch| if ch.is_alphanumeric() { ch.to_ascii_lowercase() } else { '_' }).collect();
    let name = name.trim_matches('_');
    let is_name = (3..=MOST_KIND).contains(&name.len()) && name != "error" && !name.chars().all(|ch| ch.is_ascii_digit() || ch == '_');
    is_name.then(|| name.to_string())
}

/// The words of `text` that have an underscore inside, in lower case: the names that an error is called by (`EAI_AGAIN`, `rate_limit_exceeded`).
fn names_in(text: &str) -> Vec<String> {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .map(|word| word.trim_matches('_'))
        .filter(|word| (5..=MOST_KIND).contains(&word.len()) && word.contains('_') && word.starts_with(|ch: char| ch.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase)
        .collect()
}

// ---- the status

/// The words that stand before a number to say that it is a status: `HTTP 402`, `status: 402`, `API Error: 402`, `code 402`.
const BEFORE_STATUS: &[&str] = &["http", "https", "status", "statuscode", "code", "error", "response", "returned"];
/// The words that stand after a number to say it: `402 error`, `429 Too Many Requests`, `401 Unauthorized`, `404 Not Found`, `500 Internal Server Error`.
const AFTER_STATUS: &[&str] = &[
    "error", "status", "code", "bad", "unauthorized", "payment", "forbidden", "not", "request", "too", "internal", "service", "gateway", "unprocessable",
    "overloaded", "insufficient",
];

fn is_status(code: u16) -> bool {
    (400..=599).contains(&code)
}

/// `word` as a status, where it is three digits that make one.
fn status_of(word: &str) -> Option<u16> {
    if word.len() != 3 || !word.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    word.parse().ok().filter(|code| is_status(*code))
}

/// The status of HTTP that a text says, in the forms that a status is said in: after a word that says it (`HTTP 402`, `status: 402`, `API Error: 402`,
/// `HTTP/1.1 402`), before one (`402 error`, `429 Too Many Requests`), first in the text (`402 - Insufficient Balance`), or in brackets (`(402)`). A number
/// that stands in none of these (`took 402 ms`, `port 4040`) is not one.
pub fn status_in(text: &str) -> Option<u16> {
    let words: Vec<String> = text.split(|ch: char| !ch.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).take(MOST_READ).map(str::to_ascii_lowercase).collect();
    for (at, word) in words.iter().enumerate() {
        let Some(code) = status_of(word) else { continue };
        // The version of the protocol stands between `HTTP` and the number: `HTTP/1.1 402`.
        let mut back = at;
        while back > 0 && words[back - 1].len() == 1 && words[back - 1].bytes().all(|byte| byte.is_ascii_digit()) {
            back -= 1;
        }
        let before = back.checked_sub(1).map(|index| words[index].as_str());
        let after = words.get(at + 1).map(String::as_str);
        if at == 0 || before.is_some_and(|word| BEFORE_STATUS.contains(&word)) || after.is_some_and(|word| AFTER_STATUS.contains(&word)) {
            return Some(code);
        }
    }
    bracketed_status(text)
}

/// A status that stands alone in brackets: `Insufficient Balance (402)`, `[429]`.
fn bracketed_status(text: &str) -> Option<u16> {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(4)).find_map(|at| {
        let open = bytes[at];
        let close = bytes[at + 4];
        let is_pair = matches!((open, close), (b'(', b')') | (b'[', b']'));
        if !is_pair {
            return None;
        }
        text.get(at + 1..at + 4).and_then(status_of)
    })
}

// ---- the id of a request

/// The words that stand before the id of a request, in lower case: `request_id: req_...`, `"request-id":"..."`, `[request id abc]`, `x-request-id: ...`.
const ID_MARKERS: &[&str] = &["request_id", "request-id", "request id", "requestid"];

/// The id of the request that an error carries, in any of the forms that it is said in: after a marker (`request_id: ...`, `"request_id":"..."`,
/// `(request id: ...)`, `[request-id ...]`, `x-request-id: ...`), or a word that begins `req_`. None where there is no id of at least six letters
/// with a digit in it.
pub fn request_id_of(text: &str) -> Option<String> {
    let text = crate::graphemes::head_bytes(text, MOST_READ);
    let lower = text.to_ascii_lowercase();
    for marker in ID_MARKERS {
        let mut from = 0;
        while let Some(at) = lower[from..].find(marker) {
            let end = from + at + marker.len();
            if let Some(id) = id_at(&text[end..]) {
                return Some(id);
            }
            from = end;
        }
    }
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))).find(|word| word.starts_with("req_") && is_id(word)).map(str::to_string)
}

/// Where the id stands at the start of `after`, as the bytes it takes, once the marks between a marker and an id are passed (a colon, an equals sign, quotes, a
/// backslash, a space).
fn id_span(after: &str) -> Option<(usize, usize)> {
    let start = after.len() - after.trim_start_matches(|ch: char| ch.is_whitespace() || matches!(ch, ':' | '=' | '"' | '\'' | '\\' | ']' | ')')).len();
    let len = after[start..].chars().take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-')).count();
    is_id(&after[start..start + len]).then_some((start, start + len))
}

/// The id that stands at the start of `after`, as `id_span` finds it.
fn id_at(after: &str) -> Option<String> {
    id_span(after).map(|(start, end)| after[start..end].to_string())
}

/// `text` with the ids of requests taken out: each marker and the id after it, one space in its place. A marker with no id after it goes alone.
fn without_ids(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some((at, len)) = ID_MARKERS.iter().filter_map(|marker| lower[from..].find(marker).map(|found| (from + found, marker.len()))).min() {
        out.push_str(&text[from..at]);
        out.push(' ');
        let end = at + len;
        from = id_span(&text[end..]).map_or(end, |(_, last)| end + last);
    }
    out.push_str(&text[from..]);
    out
}

/// Whether `word` is an id: long enough, and with a digit in it (`required` is a word).
fn is_id(word: &str) -> bool {
    word.len() >= LEAST_ID && word.bytes().any(|byte| byte.is_ascii_digit())
}

// ---- the table

/// What a cause is made of. A text is in a row when ANY of its parts is there and none of `unless` is: a status in the ranges, a kind name, a phrase,
/// or what `check` says of the text. It says what the row stands for, so that the table reads as a list of causes and not of words.
pub struct Row {
    /// What the row stands for, in plain words: the tests read it, and set a neighbour of the same family beside each row.
    #[cfg(any(test, test_support))]
    pub stands_for: &'static str,
    pub cause: Cause,
    /// Ranges of status (both ends in) that say it.
    pub status: &'static [(u16, u16)],
    /// Kind names that say it: whole, lower case, the words joined by `_`.
    pub kinds: &'static [&'static str],
    /// Phrases that say it, as `Parts::says` reads them.
    pub words: &'static [&'static str],
    /// A form that no phrase can say.
    pub check: Option<fn(&Parts) -> bool>,
    /// Phrases that keep the row from saying it, once they are in the text.
    pub unless: &'static [&'static str],
}

impl Row {
    pub fn is_in(&self, parts: &Parts) -> bool {
        if self.unless.iter().any(|phrase| parts.says(phrase)) {
            return false;
        }
        self.status.iter().any(|&(from, to)| parts.status.is_some_and(|code| (from..=to).contains(&code)))
            || self.kinds.iter().any(|kind| parts.kinds.iter().any(|have| have == kind))
            || self.words.iter().any(|phrase| parts.says(phrase))
            || self.check.is_some_and(|check| check(parts))
    }
}

const NONE: Row = Row { #[cfg(any(test, test_support))] stands_for: "", cause: Cause::Unknown, status: &[], kinds: &[], words: &[], check: None, unless: &[] };

/// The table of causes, in the order they are asked: the first row that a text is in is its cause. A limit of rate or plan comes before the balance of a
/// provider (a plan that ran out of credits is a limit, which an account or an agent gets round), and a refusal as it was made is the last of the statuses.
pub const ROWS: &[Row] = &[
    // What the engine and the cards say in words of their own comes before every row that reads a shape: these sentences are known by where they come from, and a shape would read a
    // refusal that says `limit` as a limit of an account, or a start that was given up on as a service that did not answer.
    Row { #[cfg(any(test, test_support))] stands_for: "an agent that was given up on for taking too long to start", cause: Cause::DidNotStart, check: Some(is_given_up_on), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "an agent that said nothing for as long as a session may take to open", cause: Cause::NoAnswer, check: Some(is_session_lapse), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "a refusal of the agent's provider that its own log said", cause: Cause::ProviderRefused, check: Some(is_provider_refusal), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "an account of a kind that the agent's provider no longer takes", cause: Cause::AccountRefused, check: Some(is_account_refusal), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "the note of a card about the silence of its agent", cause: Cause::SilentNote, check: Some(is_silent_note), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "words that say nothing a person can use", cause: Cause::NoReason, check: Some(says_nothing), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "a sentence that the engine wrote of a turn that gave up", cause: Cause::Told, check: Some(is_own), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "the one word that an agent says when it will not answer", cause: Cause::Declined, check: Some(is_declined), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "an agent that has no model that this account may use", cause: Cause::NoAllowedModel, words: &["no_allowed_model", "no_models_are_available"], ..NONE },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a model that this account is not to have",
        cause: Cause::NoModel,
        status: &[(404, 404)],
        kinds: &["model_not_found", "model_not_available"],
        words: &[
            "model_not_found",
            "not_found_error+model",
            "model_not_available",
            "model_is_not_available",
            "model_unavailable",
            "model_is_unavailable",
            "unknown_model",
            "unknown_acp_model",
            "invalid_model",
            "unsupported_model",
            "model_is_not_supported",
            "model+not_found",
            "model+does_not_exist",
            "model+do_not_have_access",
            "model+not_available_on_your_plan",
            "no_endpoints_found",
            // Gemini CLI's plain sentence for a model that its API does not know, with no body of JSON round it (`models/x is not found for API version v1beta, or is not supported for generateContent.`).
            "not_found_for_api_version",
            // The engine's own sentence of a model that a start asked for and the agent does not list (`model `x` is not offered by A (offered: ...)`): the same words of a mode or of an
            // effort have no `model` in them.
            "model+is_not_offered_by",
            // Claude Code's own sentence for a model that was chosen and is not to be had (`There's an issue with the selected model (x). It may not exist or you may not have access to it.`).
            "selected_model+may_not_exist",
        ],
        unless: &["overloaded"],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a limit of rate or of plan that the accounts read",
        cause: Cause::Limit,
        status: &[(429, 429)],
        kinds: &["rate_limit_error", "rate_limit_exceeded", "rate_limit_reached_error", "resource_exhausted", "insufficient_quota", "usage_limit_reached", "too_many_requests"],
        check: Some(is_limit),
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "an account of the provider with nothing left",
        cause: Cause::NoBalance,
        status: &[(402, 402)],
        kinds: &["insufficient_balance", "payment_required", "exceeded_current_quota_error", "billing_hard_limit_reached"],
        words: &[
            "insufficient_balance",
            "payment_required",
            "insufficient_credits",
            "no_balance",
            "out_of_balance",
            "no_resource_package",
            "billing_hard_limit",
        ],
        ..NONE
    },
    Row { #[cfg(any(test, test_support))] stands_for: "a sign in that was tried and failed", cause: Cause::SigningInFailed, words: &["signing_in_failed", "sign_in_failed", "login_failed"], ..NONE },
    // A proxy that speaks comes before the account: its 407 says `authentication` and its 403 says `forbidden`, which are the sign in and the access of the rows below.
    Row { #[cfg(any(test, test_support))] stands_for: "a proxy that wants a sign in of its own", cause: Cause::ProxySignIn, status: &[(407, 407)], check: Some(is_proxy_sign_in), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "a proxy that blocked the connection", cause: Cause::ProxyBlocked, check: Some(is_proxy_block), ..NONE },
    // A country or a network that the service does not serve says so in the service's own words, with a 403 or a 400 that the rows below read as an account that may not use the model or as a
    // request that was refused: it comes before them. Only words that name the place are here (`a region` alone is no row: the words of a file or a setting have it).
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a service that does not serve this country or network",
        cause: Cause::Region,
        kinds: &["unsupported_country_region_territory"],
        words: &[
            "country_region_or_territory",
            "unsupported_country",
            "unsupported_region",
            "country_not_supported",
            "region_not_supported",
            "not_available_in_your_region",
            "not_available_in_your_country",
            "not_available_in_your_location",
            "not_supported_in_your_region",
            "not_supported_in_your_country",
            "unavailable_in_your_region",
            "unavailable_in_your_country",
            "unavailable_in_region",
            "user_location_is_not_supported",
            "location_is_not_supported",
        ],
        ..NONE
    },
    // The block page of an edge network is the edge refusing one request, and no word on the person's sign-in whatever the agent calls it (Claude Code says `Failed to authenticate` for it): it
    // comes before the rows of a sign-in and of an account that may not use the model, since it is neither. A page that also says a sign-in of its own (a key that is not taken, `/login`) is that
    // sign-in still.
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "the block page of an edge network, which an agent may word as a refusal of the sign-in",
        cause: Cause::Refused,
        check: Some(is_edge_page),
        unless: &[
            "not_signed_in",
            "not_logged_in",
            "/login",
            "invalid_api_key",
            "invalid_x_api_key",
            "incorrect_api_key",
            "no_api_key_for_provider_route",
            "api_key_is_missing",
            "authentication_error",
            "unauthorized",
            "permission_error",
            "token_has_expired",
            "401",
        ],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a login that is missing or has run out",
        cause: Cause::SignedOut,
        status: &[(401, 401)],
        kinds: &["authentication_error", "invalid_authentication_error", "authentication_failed", "unauthenticated", "unauthorized", "invalid_api_key", "api_key_invalid"],
        words: &[
            "not_signed_in",
            "not_logged_in",
            "/login",
            "authentication",
            "authenticate",
            "unauthenticated",
            "unauthorized",
            "invalid_api_key",
            "invalid_x_api_key",
            "incorrect_api_key",
            "api_key_not_valid",
            // A key that is not there at all, by the whole sentence of each agent that says it so: dsh on a first message from a home with none (`no API key for provider route ...; store DEEPSEEK_API_KEY ...`) and
            // Gemini CLI with none set (`Gemini API key is missing or not configured.`). The person has not signed in, and the line is the same sign-in as for a key that is not taken. A bare `no API key` is no longer
            // one: omp and pi say theirs with `/login` beside it (above), and the same few words from a tool or another agent are another problem.
            "no_api_key_for_provider_route",
            "api_key_is_missing",
            "token_has_expired",
            "token_expired",
            "invalid_token",
            // A login that ran out in the middle of the work, said in words with no code: Codex's refresh token that was used up, revoked or has gone (`Your access token could not be refreshed because
            // your refresh token was already used. Please log out and sign in again.`) ends in the first of these, and the others say the same thing their own way.
            "sign_in_again",
            "signing_in_again",
            "log_in_again",
            "login_again",
            "login_required",
            "log_in_required",
            "sign_in_required",
            "logged_out",
        ],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "an account that may not use it",
        cause: Cause::NoAccess,
        status: &[(403, 403)],
        kinds: &["permission_error", "permission_denied", "forbidden"],
        words: &["does_not_have_permission", "do_not_have_permission", "forbidden"],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "what was asked is longer than the model takes",
        cause: Cause::TooLong,
        status: &[(413, 413)],
        kinds: &["context_length_exceeded", "request_too_large", "string_above_max_length", "max_tokens_exceeded"],
        words: &[
            "prompt_is_too_long",
            "input_is_too_long",
            "maximum_context_length",
            "context_length",
            "context_window",
            "too_many_tokens",
            "request_too_large",
            "request_exceeds_the_maximum",
            "reduce_the_length",
            "exceeded_model_token_limit",
        ],
        ..NONE
    },
    // A disk that is full is said by the system in its own words, whichever system it is: the Unix and the Node words, the number of the error, the Windows sentence, SQLite's, and the plain one.
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a disk with no room left to write on",
        cause: Cause::DiskFull,
        words: &["no_space_left_on_device", "enospc", "os_error_28", "os_error_112", "not_enough_space_on_the_disk", "database_or_disk_is_full", "disk_is_full"],
        ..NONE
    },
    Row { #[cfg(any(test, test_support))] stands_for: "a session that another program has open", cause: Cause::InUse, check: Some(is_held), ..NONE },
    Row { #[cfg(any(test, test_support))] stands_for: "a session that the agent no longer has", cause: Cause::SessionGone, words: &["no_rollout_found", "resource_not_found"], check: Some(is_gone), ..NONE },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a session that the agent could not load",
        cause: Cause::NotLoaded,
        words: &["session_load", "session_loading", "session_loaded", "not_resumable"],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a service that did not answer in time",
        cause: Cause::TimedOut,
        status: &[(408, 408), (504, 504)],
        kinds: &["deadline_exceeded", "request_timeout", "timeout_error", "api_timeout_error", "gateway_timeout", "etimedout", "esockettimedout"],
        words: &["timed_out", "timeout", "time_out", "gateway_timeout", "deadline_exceeded", "request_timeout", "etimedout", "esockettimedout"],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a name of a service that has no address",
        cause: Cause::NoAddress,
        kinds: &["eai_again"],
        words: &[
            "enotfound",
            "eai_again",
            "getaddrinfo",
            "dns_error",
            "dns_lookup",
            "could_not_resolve",
            "name_or_service_not_known",
            "no_such_host",
            "nodename_nor_servname",
            "unknown_host",
            "temporary_failure_in_name_resolution",
            "name_resolution",
        ],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a certificate or a key of the other end that was not accepted",
        cause: Cause::NotVerified,
        words: &[
            "certificate",
            "self_signed",
            "x509",
            "ssl",
            "tls_alert",
            "handshake_failure",
            "unable_to_get_issuer_cert_locally",
            "host_key_verification_failed",
            "remote_host_identification_has_changed",
            "cert_has_expired",
            "cert_not_yet_valid",
        ],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a connection that was refused dropped or lost",
        cause: Cause::Lost,
        words: &[
            "connection_reset",
            "econnreset",
            "econnrefused",
            "ehostunreach",
            "enetunreach",
            "epipe",
            "broken_pipe",
            "connection_closed",
            "connection_refused",
            "connection_failed",
            "connection_lost",
            "connection_dropped",
            "connection_aborted",
            "connection_error",
            "socket_hang_up",
            "unexpected_eof",
            "early_eof",
            "network_error",
            "network_is_unreachable",
            "no_route_to_host",
            "fetch_failed",
            "stream_disconnected",
            "tls_handshake",
            // What Claude Code's own program says when it cannot get to the API (`API Error: Unable to connect to API (ConnectionRefused)`): the runtime's code is one word in it.
            "unable_to_connect",
            "connectionrefused",
            "connectionclosed",
            "failedtoopensocket",
        ],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a service that is overloaded or has a fault of its own",
        cause: Cause::Busy,
        status: &[(500, 599)],
        kinds: &["overloaded_error", "api_error", "server_error", "internal_server_error", "service_unavailable", "bad_gateway", "overloaded"],
        words: &[
            "overloaded",
            "service_unavailable",
            "bad_gateway",
            "internal_server_error",
            "upstream_server_error",
            "server_error",
            "temporarily_unavailable",
            "unavailable",
            // What OpenAI says of a 500: an agent that puts its own words before it (`turn failed: llm-x: 500 The server...`) leaves the number where no form of a status reads it.
            "server_had_an_error_while_processing_your_request",
        ],
        ..NONE
    },
    Row {
        #[cfg(any(test, test_support))]
        stands_for: "a request that was refused as it was made",
        cause: Cause::Refused,
        status: &[(400, 499)],
        kinds: &["invalid_request_error", "invalid_request", "invalid_argument", "unprocessable_entity", "bad_request", "failed_precondition", "content_policy_violation", "invalid_prompt"],
        words: &["request_was_refused", "bad_request", "unprocessable_entity", "invalid_request", "invalid_argument", "content_policy", "safety_system"],
        ..NONE
    },
];

/// The cause of a text: the first row that it is in, and `Unknown` where no row says it.
pub fn cause_of(parts: &Parts) -> Cause {
    ROWS.iter().find(|row| row.is_in(parts)).map_or(Cause::Unknown, |row| row.cause)
}

/// How each library says that a certificate is out of its dates, whether it ran out or has not begun: OpenSSL, curl, Python and Go (`certificate has expired`, and Go's one sentence for both,
/// `expired or is not yet valid`), Node (`CERT_HAS_EXPIRED`, `CERT_NOT_YET_VALID`), rustls (`invalid peer certificate: Expired` and `NotValidYet`, and their forms with a context), the system's own
/// (`The certificate for this server has expired`). A certificate that is not trusted (an issuer that nobody knows, one that signed itself), that is for another name or that was revoked says
/// none of these, and the clock has nothing to do with it.
const OUT_OF_DATE: &[&str] = &[
    "certificate_has_expired",
    "certificate_is_expired",
    "certificate_expired",
    "certificate_expiredcontext",
    "cert_has_expired",
    "certificate_for_this_server_has_expired",
    "certificate_is_not_yet_valid",
    "certificate_not_yet_valid",
    "certificate_notvalidyet",
    "certificate_notvalidyetcontext",
    "cert_not_yet_valid",
    "certificate_for_this_server_is_not_yet_valid",
];

/// Whether a certificate was not accepted for its dates. A computer whose clock is wrong (after a sleep, with a dead battery, in a virtual machine that was restored) meets every certificate that
/// there is as one that has run out or has not begun, so this is the one refusal of a certificate that the date and time of the computer can mend.
pub fn is_out_of_date(parts: &Parts) -> bool {
    cause_of(parts) == Cause::NotVerified && OUT_OF_DATE.iter().any(|phrase| parts.says(phrase))
}

/// The note that the card of a failure sets under its line where a certificate was out of its dates (`is_out_of_date`): what the dates say and where to look, which is the clock of the computer that
/// the agent runs on (`local`: this Mac, in the place of System Settings that has it; otherwise the computer that the Thread is on, which this window cannot name a page of). None for every other
/// refusal of a certificate, and for every other failure.
pub fn clock_note(said: &str, local: bool) -> Option<String> {
    if !is_out_of_date(&parts_of(said)) {
        return None;
    }
    let step = if local { tr!(crate::os_words::system_words(say::CHECK_CLOCK)) } else { tr!(say::CHECK_CLOCK_THERE) };
    Some(crate::io_words::with_next(tr!(say::OUT_OF_DATE), step))
}

/// Whether the words say nothing that a person could use: all of them, or the first sentence of the first line once the name of a code and its brackets
/// are off (`Internal error (<none>)`, `Error: null`), is the program's own word for "it failed" or the placeholder that stands where its message was
/// missing (`<none>`, `(null)`, `undefined`, `N/A`). The list is closed: a sentence that only begins with one of them (`None of the files could be read`)
/// is the program's own words.
fn says_nothing(parts: &Parts) -> bool {
    is_nothing(&parts.whole) || is_nothing(first_reason(&parts.whole))
}

/// Whether `text` is one of the words that say nothing.
fn is_nothing(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    let lower = lower.trim_end_matches('.').trim();
    // `it failed` is what the engine puts where an agent's error had no message (`acp::wire`): the same nothing.
    if matches!(lower, "" | "error" | "failed" | "it failed" | "turn failed" | "unknown error" | "an error occurred" | "internal error") {
        return true;
    }
    let word = lower.strip_prefix(['<', '(', '[']).and_then(|rest| rest.strip_suffix(['>', ')', ']'])).unwrap_or(lower).trim();
    ["none", "null", "nil", "undefined", "n/a"].contains(&word)
}

/// `whole` without the name of a code and its brackets in front of it (`Internal error (the reason)`, as `failure_words` reads it) and without `Error:`: where
/// the reason of the text begins.
fn first_reason_start(whole: &str) -> &str {
    let text = super::without_code_name(whole.trim()).trim();
    if text.get(..6).is_some_and(|head| head.eq_ignore_ascii_case("error:")) { text[6..].trim() } else { text }
}

/// The reason in the first sentence of the first line of `whole`, as `first_reason_start` begins it.
fn first_reason(whole: &str) -> &str {
    let line = first_reason_start(whole.trim().lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default());
    let end = line.find(". ").map_or(line.len(), |at| at + 1);
    line[..end].trim().trim_end_matches('.').trim_end()
}

fn is_declined(parts: &Parts) -> bool {
    parts.lower().trim().trim_end_matches('.') == "it refused"
}

fn is_limit(parts: &Parts) -> bool {
    crate::accounts::is_rate_limit_error(&parts.whole)
}

fn is_held(parts: &Parts) -> bool {
    is_in_use(&parts.lower())
}

/// Whether the words are the page that an edge network puts in front of a service when it blocks a request: the status of a refusal (`403`, `Forbidden`) and a mark of whose page it is (its own
/// name, the id of the request that its header carries, the titles of its block and of its check). The same request a little later is let through, so it is a refusal as it was made. The engine reads
/// the same page to send the turn again (`retry::is_edge_block`).
fn is_edge_page(parts: &Parts) -> bool {
    (parts.status == Some(403) || parts.says("403") || parts.says("forbidden"))
        && ["cloudflare", "cf_ray", "attention_required", "just_a_moment"].iter().any(|mark| parts.says(mark))
}

/// Whether `word` of a text is an address and not a word: it has a scheme (`https://`), begins `www.`, or is a host and a port (`api.example.com:443`).
fn is_address(word: &str) -> bool {
    let word = word.trim_matches(|ch: char| matches!(ch, '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | '`' | ',' | ';'));
    word.contains("://") || word.starts_with("www.") || word.rsplit_once(':').is_some_and(|(host, port)| host.contains('.') && !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Whether a proxy speaks in the words and says one of `phrases`: the words are read once the addresses in them are taken out, for the word `proxy` in the name of a host
/// (`https://llm-proxy.corp.example/v1`) says where the agent was going and not that a proxy answered.
fn proxy_says(parts: &Parts, phrases: &[&str]) -> bool {
    let bare = parts_of(&parts.whole.split_whitespace().filter(|word| !is_address(word)).collect::<Vec<_>>().join(" "));
    bare.says("proxy") && phrases.iter().any(|phrase| bare.says(phrase))
}

/// A proxy that asks for its own sign in, in the words of its answer (`Proxy Authentication Required`, the header `Proxy-Authenticate`); its status 407 is a row's own.
fn is_proxy_sign_in(parts: &Parts) -> bool {
    proxy_says(parts, &["authentication", "authenticate"])
}

/// A proxy that blocked the connection: it says so (`blocked`, `forbidden`, `not allowed`, `access denied`), or it answered `403` to the `CONNECT` that opens the way through it.
fn is_proxy_block(parts: &Parts) -> bool {
    proxy_says(parts, &["blocked", "forbidden", "403", "not_allowed", "access_denied"])
}

fn is_gone(parts: &Parts) -> bool {
    is_session_gone(&parts.lower()) || is_named_session_gone(parts)
}

/// How a sentence that names a session ends when it says that the agent has not got it (`Session "abc-123" not found`, `session abc does not exist`): each is a phrase
/// as `Parts::says` reads them.
const NOT_THERE: &[&str] = &["not_found", "does_not_exist", "is_gone", "was_not_found", "no_longer_exists"];

/// Whether the words name a session, with one word (its name) or none after `session`, and then say that it is not there.
fn is_named_session_gone(parts: &Parts) -> bool {
    let lower = parts.lower();
    let words: Vec<&str> = lower.split_whitespace().map(|word| word.trim_matches(|ch: char| !ch.is_alphanumeric())).collect();
    words.iter().enumerate().filter(|(_, word)| **word == "session").any(|(at, _)| {
        NOT_THERE.iter().any(|end| {
            let end: Vec<&str> = end.split('_').collect();
            [at + 1, at + 2].into_iter().any(|from| words.get(from..).is_some_and(|tail| tail.starts_with(&end)))
        })
    })
}

/// The phrases that say a limit is of the person's plan and not of the rate of the requests: they are read as the words of `Parts::says`.
const PLAN_WORDS: &[&str] = &[
    "insufficient_quota",
    "exceeded_your_current_quota",
    "usage_limit",
    "plan_limit",
    "monthly_limit",
    "spending_limit",
    "weekly_limit",
    "out_of_credits",
    "credit_balance",
    "used_all_available_credits",
];

/// Which of the two limits the words are of: a plan's (`Plan limit reached`) where a phrase of the plan is there, a rate's otherwise.
pub fn limit_kind(parts: &Parts) -> LimitKind {
    if PLAN_WORDS.iter().any(|phrase| parts.says(phrase)) { LimitKind::Plan } else { LimitKind::Rate }
}

/// A sentence that the engine writes of a turn that failed: the words that it begins with and the words that it ends with, in lower case, and what it says.
/// The engine's own words are a channel and not a shape, so they are a table of their own, and the line is the sentence whole or none.
pub struct Own {
    /// What the sentence stands for, in plain words: the tests read it.
    #[cfg(any(test, test_support))]
    pub stands_for: &'static str,
    pub lead: &'static str,
    pub end: &'static str,
}

/// How long the name of the agent may be, between the lead and the end of an engine's sentence.
const MOST_NAME: usize = 40;

pub const OWN: &[Own] = &[
    Own { #[cfg(any(test, test_support))] stands_for: "a turn that ran out of tries and has no answer", lead: "the answer did not come after ", end: " tried again" },
    Own { #[cfg(any(test, test_support))] stands_for: "a thread that stopped before it was up", lead: "it stopped before it was up", end: "" },
    // The code that it ended with and what it printed first are behind `more`, as the engine said them.
    Own { #[cfg(any(test, test_support))] stands_for: "a program of the agent that ended", lead: "the agent ended", end: "" },
    // The line of a picture that was left out because the model behind the agent reads text only (`acp::engine::text_only`): the name of the agent stands between.
    Own { #[cfg(any(test, test_support))] stands_for: "a model that was found to read text only", lead: "the model ", end: " is using reads text only, so the picture did not go" },
];

/// The engine's own sentence at the start of `whole` (a code's name and its brackets, or `Error:`, may stand in front of it, as `Failure::said` writes them): from its
/// lead to its end, with only a name (no mark of a code, no number of a status) between.
fn own_sentence(whole: &str) -> Option<&str> {
    let text = first_reason_start(whole);
    let lower = text.to_ascii_lowercase();
    OWN.iter().find_map(|own| {
        let rest = lower.strip_prefix(own.lead)?;
        if own.end.is_empty() {
            // A sentence that ends where its lead does is followed by a mark or by nothing, and is not the start of another (`the agent ended up with no files`).
            return rest.trim_start().chars().next().is_none_or(|ch| !ch.is_alphanumeric()).then(|| &text[..own.lead.len()]);
        }
        let name_len = rest.find(own.end)?;
        let name = &rest[..name_len];
        let is_name = name.len() <= MOST_NAME && !name.contains(['\n', ':', '{', '}', '(', ')', '[', ']', '"']);
        is_name.then(|| &text[..own.lead.len() + name_len + own.end.len()])
    })
}

/// The first note that a card of an agent says of its own silence (`silent_start_note`: OpenCode with no provider says nothing, not even an error), where `said` is
/// that note: the card knows why this agent is silent, and its words are written for a person, so the line is the note's first sentence (the whole of it is behind
/// `more`). It is a channel, as the engine's own sentences are, and no shape.
fn silent_note_line(said: &str) -> Option<String> {
    let said = said.trim();
    let is_a_note = crate::vendors::all().iter().any(|id| id.spec().acp_quirks.silent_start_note() == Some(said));
    is_a_note.then(|| cut_at_word(said.split_once(". ").map_or(said, |(first, _)| first).trim_end_matches('.'), MOST_LINE))
}

/// Whether the engine gave up on the agent for taking too long to start (`is_start_timeout`: its three sentences, one for each way that a start is waited for).
fn is_given_up_on(parts: &Parts) -> bool {
    super::is_start_timeout(&parts.whole)
}

/// Whether the engine gave up on a session that the agent was asked for and never answered (`is_session_timeout`).
fn is_session_lapse(parts: &Parts) -> bool {
    super::is_session_timeout(&parts.whole)
}

/// Whether the engine told the failure with the agent's own words of a refusal of its provider (`own_log::told`).
fn is_provider_refusal(parts: &Parts) -> bool {
    crate::vendors::own_log::words_of(&parts.whole).is_some()
}

/// Whether the words are the refusal that Google gives a personal account in Gemini CLI, as the program said it or as the engine told it (`Engine::account_refused`).
fn is_account_refusal(parts: &Parts) -> bool {
    crate::vendors::gemini::individuals_refused(&parts.whole)
}

/// Whether the words are the note that a card of an agent has of its own silence, whole.
fn is_silent_note(parts: &Parts) -> bool {
    silent_note_line(&parts.whole).is_some()
}

fn is_own(parts: &Parts) -> bool {
    own_sentence(&parts.whole).is_some()
}

/// The engine's sentence as the line: with a capital in front and no full stop.
fn own_line(parts: &Parts) -> String {
    own_sentence(&parts.whole).map(capitalised).unwrap_or_default()
}

/// What a failure is told as: the line, the one button and the second way out (where a provider's refusal has one), from the words as the agent said them
/// (the program's own prefix `it failed:` is gone, `clean_error_words`). `next_profile` and `next_agent` are what a limit is got round with, and `now`
/// is the time that a limit that lifts at a time is read at.
pub fn tell(said: &str, next_profile: Option<&str>, next_agent: Option<VendorId>, now: i64) -> (String, Option<Action>, Option<Action>) {
    let parts = parts_of(said);
    let cause = cause_of(&parts);
    if cause != Cause::Limit {
        return (cause.line(&parts), Some(cause.action()), cause.also(next_agent));
    }
    let reset = crate::accounts::parse_reset_at(said, now);
    let wait = reset.filter(|&at| at > now).map(|at| super::format_reset_wait(at - now));
    // A time that the words gave and that is past: the limit has lifted, and the agent that stopped is the one to ask again.
    let lifted = reset.is_some_and(|at| at <= now);
    let action = match (next_profile.map(str::trim).filter(|profile| !profile.is_empty()), next_agent.filter(|_| !lifted)) {
        (Some(profile), _) => Action::SwitchAccount { profile: profile.to_string() },
        (None, Some(agent)) => Action::ContinueWith(agent),
        (None, None) => Action::TryAgain,
    };
    (cut_at_word(&limit_line(&parts, wait.as_deref()), MOST_LINE), Some(action), None)
}

/// The line of a limit: the model's where the words say that the limit is one model's (`Opus limit reached`, the account's other models work), else which kind of limit it is (`limit_kind`).
fn limit_line(parts: &Parts, wait: Option<&str>) -> String {
    match crate::accounts::model_limit_of(&parts.whole) {
        Some(model) => words::model_limit(&model, wait),
        None => words::limit(limit_kind(parts), wait),
    }
}

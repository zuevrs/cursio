//! What `gh` says when the cause is the network, GitHub's own servers or its rate limit (fix132 r5, F17).
//!
//! A dropped connection used to reach the window as `gh said: Post "https://api.github.com/graphql": unexpected EOF`, and the loop that looks
//! after a pull request took that for GitHub's refusal of a merge and stopped. What `gh` printed is read by SHAPE, never by a bare word: Go's
//! own line for a request that did not get through (`Post "URL": cause`), `gh`'s line for a name that did not resolve, a line that is an HTTP
//! status and no more, and the lines in which GitHub says that a limit is reached. A branch called `EOF`, or a pull request titled "Raise the
//! i/o timeout", is the person's text and stays what it is (the hostile rows of `network_tests.rs`). Only what `gh` printed on its error
//! stream is read: its output stream carries lists of the repository's own names (a check called `HTTP 503 smoke`).

use serde::{Deserialize, Serialize};

/// Why GitHub could not be used just now, and what mends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unreachable {
    /// The connection did not hold: a name that did not resolve, a reset, a refusal, a timeout, an end of the stream.
    Network,
    /// GitHub answered that a gateway or a service is down (HTTP 502, 503 or 504).
    Server { status: u16 },
    /// GitHub's rate limit, the primary one or the secondary one, or a 429. `wait_secs` is the time `gh` said to wait, when it said a number.
    RateLimit { wait_secs: Option<u64> },
    /// The connection is made and the certificate that came back (GitHub's, or a proxy's in between) is not accepted.
    Certificate,
}

impl Unreachable {
    /// The sentence for a person. It is what an error says first, and `gh`'s own line comes behind it, never in front.
    pub fn words(&self) -> String {
        match self {
            Unreachable::Network => tr!("could not reach GitHub (the network dropped); try again in a moment").to_string(),
            // "error 503", not "HTTP 503": the word of the web is one that only the code knows (`words_insiders_tests`); gh's own line, which says HTTP,
            // stands behind this sentence.
            Unreachable::Server { status } => tr_f!("GitHub did not answer (error {status}); try again in a moment", status = status),
            Unreachable::RateLimit { wait_secs: Some(secs) } => {
                // A whole minute at least: a wait that is told shorter than it is sends a person back to a limit that is still there.
                let secs = if *secs >= 60 { secs.div_ceil(60).saturating_mul(60) } else { *secs };
                tr_f!("GitHub's rate limit is reached; try again in {}", crate::elapsed::span_fine(secs))
            }
            Unreachable::RateLimit { wait_secs: None } => tr!("GitHub's rate limit is reached; try again later").to_string(),
            Unreachable::Certificate => tr!("could not reach GitHub safely (its certificate was not accepted); check the date and any proxy").to_string(),
        }
    }

    /// Whether waiting is the whole cure: a loop that looks after a pull request goes on waiting for it. A certificate that is not accepted stays so.
    pub fn passes(&self) -> bool {
        !matches!(self, Unreachable::Certificate)
    }
}

/// How GitHub was out of reach, if what `gh` printed on its error stream says it: the first line that has the shape of one decides.
pub(crate) fn unreachable_of(said: &str) -> Option<Unreachable> {
    said.lines().map(str::trim).filter(|line| !line.is_empty()).find_map(unreachable_of_line)
}

fn unreachable_of_line(line: &str) -> Option<Unreachable> {
    // `gh`'s own line when a name does not resolve (its `printError`); the next line asks to check the connection.
    if line.starts_with("error connecting to ") {
        return Some(Unreachable::Network);
    }
    let said = without_leads(line);
    rate_limit(said).or_else(|| status(said)).or_else(|| transport(line)).or_else(|| git_transport(line))
}

/// A line without what `gh` puts in front of its words: the `gh: ` of `gh api`, the cross of the commands that print one, and the `GraphQL: `
/// of an error of the interface.
fn without_leads(line: &str) -> &str {
    let mut said = line;
    while let Some(rest) = ["gh: ", "X ", "GraphQL: "].iter().find_map(|lead| said.strip_prefix(lead)) {
        said = rest.trim_start();
    }
    said
}

/// `HTTP 502: Bad Gateway (https://api.github.com/graphql)` as `(502, "Bad Gateway (https://...)")`, and `HTTP 502 (url)` as `(502, "(url)")`.
fn http_lead(said: &str) -> Option<(u16, &str)> {
    let rest = said.strip_prefix("HTTP ")?;
    let digits = rest.get(..3).filter(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()))?;
    let after = &rest[3..];
    let message = match after.strip_prefix(": ") {
        Some(message) => message,
        None if after.is_empty() || after.starts_with(' ') => after.trim_start(),
        None => return None,
    };
    Some((digits.parse().ok()?, message))
}

/// What GitHub says when it holds a request back for the number of them: the words of both limits, and a 429 whatever it says. `HTTP 403:` only
/// goes before the words of a limit, since a 403 says other things too (a token that may not do it).
fn rate_limit(said: &str) -> Option<Unreachable> {
    const LEADS: &[&str] = &[
        "api rate limit",
        "you have exceeded a secondary rate limit",
        "you have triggered an abuse detection mechanism",
    ];
    let (code, message) = http_lead(said).map_or((None, said), |(code, message)| (Some(code), message));
    let low = message.to_lowercase();
    let says = LEADS.iter().any(|lead| low.starts_with(lead));
    (code == Some(429) || (says && matches!(code, None | Some(403)))).then(|| Unreachable::RateLimit { wait_secs: wait_in(&low) })
}

/// How long `gh` said to wait, when it said a number: `try again in 12 minutes`, `wait 60 seconds`, `Retry-After: 60`. `a few minutes` is no number.
fn wait_in(low: &str) -> Option<u64> {
    const LEADS: &[&str] = &["retry-after: ", "retry after ", "try again in ", "retry in ", "wait ", "resets in ", "reset in "];
    LEADS.iter().find_map(|lead| {
        let rest = &low[low.find(lead)? + lead.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let number: u64 = digits.parse().ok()?;
        let unit: String = rest[digits.len()..].trim_start().chars().take_while(char::is_ascii_alphabetic).collect();
        let each = match unit.as_str() {
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            // `Retry-After` is in seconds when it says no more.
            "" if lead.starts_with("retry") => 1,
            _ => return None,
        };
        Some(number.saturating_mul(each).min(24 * 3600))
    })
}

/// A gateway or a service that is down, as `gh` prints a status: `HTTP 503: Service Unavailable (URL)`, `HTTP 502 (URL)`, and the end that
/// `gh api` gives its line, `Bad Gateway (HTTP 502)`. A line with a tab in it is a row of a list and not a status.
fn status(said: &str) -> Option<Unreachable> {
    if said.contains('\t') {
        return None;
    }
    let code = match http_lead(said) {
        Some((code, _)) => code,
        None => said.strip_suffix(')')?.rsplit_once("(HTTP ")?.1.parse().ok()?,
    };
    matches!(code, 502..=504).then_some(Unreachable::Server { status: code })
}

/// Go's own words for a request that did not get through: `Post "https://api.github.com/graphql": unexpected EOF`, or only the end of it where a
/// wrapper kept no more (`dial tcp ...`). The cause must be one that Go names for a connection; a request that was refused for another reason
/// (`unsupported protocol scheme`) is not this.
fn transport(line: &str) -> Option<Unreachable> {
    for method in ["Get", "Post", "Put", "Patch", "Delete", "Head"] {
        let lead = format!("{method} \"http");
        let mut from = 0;
        while let Some(at) = line[from..].find(&lead).map(|at| at + from) {
            from = at + lead.len();
            // The request is the start of the line, or comes after a wrapper's `: `.
            if at != 0 && !line[..at].ends_with(": ") {
                continue;
            }
            if let Some(end) = line[at..].find("\": ") {
                return cause(&line[at + end + 3..]);
            }
            // None after this one is none after the ones that follow it: the rest of the line is not read again for each of them, which took the square of a line of requests.
            break;
        }
    }
    ["dial tcp", "read tcp", "write tcp"].iter().find_map(|op| {
        let at = line.find(op).filter(|at| *at == 0 || line[..*at].ends_with(": "))?;
        cause(&line[at..])
    })
}

/// Go's error for an operation on a connection: `dial tcp 140.82.121.6:443: ...`, `dial tcp: lookup ...`, `read tcp 10.0.0.2:5->140.82.121.6:443: ...`.
/// What follows the two words is an address or a colon, so a branch called `dial tcp fix` is not one.
fn net_op(text: &str) -> bool {
    ["dial tcp", "read tcp", "write tcp"].iter().any(|op| {
        text.strip_prefix(op).is_some_and(|rest| {
            rest.starts_with(':') || rest.strip_prefix(' ').is_some_and(|rest| rest.starts_with(|ch: char| ch.is_ascii_digit() || ch == '['))
        })
    })
}

/// The cause that Go gives for a connection: an end of the stream, a dial, a read or a write, a timeout, a reset, a name that did not resolve, a
/// certificate that is not accepted.
fn cause(text: &str) -> Option<Unreachable> {
    const HEADS: &[&str] = &[
        "unexpected eof",
        "read: ",
        "write: ",
        "net/http:",
        "context deadline exceeded",
        "tls:",
        "http2:",
        "proxyconnect",
        "remote error:",
        "i/o timeout",
        "connection reset",
        "connection refused",
        "lookup ",
        "use of closed network connection",
        "stream error",
        "wsarecv",
        "wsasend",
    ];
    let low = text.trim().to_lowercase();
    if low.contains("x509:") || low.contains("tls: failed to verify certificate") {
        return Some(Unreachable::Certificate);
    }
    (low == "eof" || net_op(&low) || HEADS.iter().any(|head| low.starts_with(head))).then_some(Unreachable::Network)
}

/// What git says when `gh` has it push or fetch and the network is the cause (`gh pr create` pushes the branch first): the line of git's own
/// (`fatal: unable to access 'URL': Could not resolve host: github.com`) and ssh's (`ssh: connect to host github.com port 22: Operation timed out`).
fn git_transport(line: &str) -> Option<Unreachable> {
    const WORDS: &[&str] = &[
        "could not resolve host",
        "failed to connect",
        "connection timed out",
        "operation timed out",
        "connection reset",
        "couldn't connect to server",
        "network is unreachable",
        "ssl connection timeout",
        "recv failure",
        "empty reply from server",
        "ssl_read",
        "ssl_connect",
    ];
    let low = line.to_lowercase();
    if let Some(rest) = low.strip_prefix("fatal: unable to access ") {
        let cause = rest.split_once("': ").map_or(rest, |(_, cause)| cause);
        if cause.contains("ssl certificate problem") {
            return Some(Unreachable::Certificate);
        }
        return WORDS.iter().any(|word| cause.contains(word)).then_some(Unreachable::Network);
    }
    let rest = low.strip_prefix("ssh: ")?;
    let down = rest.starts_with("connect to host ")
        && ["operation timed out", "connection timed out", "network is unreachable", "no route to host", "connection refused"]
            .iter()
            .any(|word| rest.ends_with(word));
    (rest.starts_with("could not resolve hostname") || down).then_some(Unreachable::Network)
}

/// Whether what a failed git printed has a line in the shape that git or ssh gives to a connection that did not come about (`git_transport`): a push, a
/// pull or a fetch over ssh that timed out or was refused, or over https that could not connect. The shape is read, not a bare word, so a branch called
/// `connection refused` is a branch; a certificate that was not accepted is not the network and says so another way.
pub(super) fn git_could_not_connect(said: &str) -> bool {
    said.lines().map(str::trim).any(|line| git_transport(line) == Some(Unreachable::Network))
}

#[cfg(test)]
mod git_connect_tests;
#[cfg(test)]
mod huge_waits_tests;
#[cfg(test)]
mod linear_tests;

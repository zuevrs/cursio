//! A record of the failed requests of one page of the person's own browser, made when the person asks for it. The person arms it for the tab in front, reproduces the problem, and the record ends
//! by itself when the requests have gone quiet (or when the person stops it, the page is left, or the tab is closed). It lists the requests that failed (a status of 400 or more, or no answer at all)
//! with their method, an address cut down to host and path, what happened and how long it took.
//!
//! WHAT IT NEVER HOLDS. The page's script reports a request to the window as it begins and as it ends, and the window keeps only what is in `Row`: the method, the address made small (`minimize`:
//! the credentials, the query and the fragment are dropped, and so is any part of the path that looks like a key, a token, an id or an address of a person, and all that follows a part whose
//! escapes cannot be read to the end), the status or the way it failed, and
//! the time. No body, header or cookie is read by the script, so none can be kept; nothing is written to a file or to the window's log; the address leaves the page already cut to scheme, host and path
//! (the script does it) and is cut again here, in a message that lives for the length of one call. A record exists only after the person asked for it (`Capture::new`), only for the tab it was asked for, and only until it ends: nothing that happened before is collected.
//!
//! WHAT IT SEES. The system's web view has no log of the requests of a page that a program may read, so the script is put into the page itself and wraps `fetch` and `XMLHttpRequest`
//! (`Sees::Scripts`): the requests that the page's own scripts make, and not the loading of images, styles, scripts and frames. A view that cannot do even that says `Sees::Nothing`, and the
//! window says so: "no failures" is said only of a record that was in place (`Capture::hooked`) and that coverage is said with it. This file is the whole of the rule: the window decides nothing
//! of what is kept.

use crate::browser::annotate::{opaque, secret_name};
use crate::graphemes;
use crate::wire;
use std::collections::BTreeMap;

/// How long an armed record waits for the attempt to begin before it ends with nothing (a minute: the person reproduces the problem in this time).
pub const LIFETIME_MS: u64 = 60_000;
/// The longest an attempt is followed, from its first request.
pub const ATTEMPT_MS: u64 = 30_000;
/// An attempt is over when nothing is in flight and nothing has happened for this long, and when nothing has happened for the longer one (a request that stays open for good: a stream).
pub const QUIET_MS: u64 = 2_000;
pub const LONG_QUIET_MS: u64 = 8_000;
/// The page's script has to say it is in place within this time, or the record says it could not begin: a record that was never in place must not say "no failures".
pub const HOOK_MS: u64 = 2_500;
/// What is kept at most: failed rows, requests counted (the record ends when more are made), requests followed at once, and the bytes of one message of the page.
pub const MOST_ROWS: usize = 30;
pub const MOST_SEEN: u32 = 500;
pub const MOST_PENDING: usize = 64;
pub const MOST_MESSAGE: usize = 4096;
/// The longest address that is shown, and how many parts of a path are kept.
const ADDRESS_MOST: usize = 120;
const MOST_SEGMENTS: usize = 8;
/// What stands where something was left out.
const GAP: &str = "\u{2026}";

/// What a page view can see of the requests of its page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sees {
    /// Nothing: the view has no way to look, and a record cannot be made.
    #[default]
    Nothing,
    /// The requests that the page's own scripts make (`fetch`, `XMLHttpRequest`).
    Scripts,
}

/// Why a record ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The attempt ran and the requests went quiet.
    Done,
    /// The person stopped it.
    Stopped,
    /// Nothing began within `LIFETIME_MS`, or the attempt went on past `ATTEMPT_MS`.
    Expired,
    /// More was happening than a record keeps (`MOST_ROWS`, `MOST_SEEN`).
    Full,
    /// The page was left (another page in the tab, another tab in front).
    Left,
    /// The page's script was never heard from: nothing was recorded, and nothing can be said of the failures.
    Unhooked,
}

/// Where a record stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Armed,
    Ended(Stop),
}

/// What an ended record can honestly say, so that "nothing failed" is never said of a record that was not in a position to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Summary {
    /// Some requests failed: how many rows, of how many requests seen.
    Failed { failed: usize, seen: u32 },
    /// The record was in the page and none of the requests it saw failed.
    NoFailures { seen: u32 },
    /// The record was in the page and the page made no request.
    NothingSeen,
    /// The record never got into the page: nothing can be said of the failures.
    CouldNotBegin,
}

/// How a request failed when it did not get an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No answer: the connection failed, the server was not there, or the browser refused (a blocked cross-origin request is this).
    Network,
    Timeout,
}

/// What came of a request that is a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Status(u16),
    Failed(Why),
}

/// A failed request, as small as it can be said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub method: String,
    /// Scheme, host and the parts of the path that are not secret (`minimize`).
    pub address: String,
    /// Where a redirect ended, made as small as the address, when it was not the address.
    pub to: Option<String>,
    pub outcome: Outcome,
    pub took_ms: u32,
}

/// How the page's script says a request failed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Network,
    Timeout,
    /// The page itself gave the request up: not a failure of the request.
    Aborted,
}

/// What a message of the page's script says. The addresses in it are the page's own and are made small the moment they are taken (`Capture::observe`); no `Debug` of this says one.
pub enum Seen {
    /// The script is in place in the document.
    Hello,
    Start { id: u32, method: String, address: String },
    Done { id: u32, status: u16, to: Option<String>, took_ms: u32 },
    Failed { id: u32, why: Failure, took_ms: u32 },
}

impl std::fmt::Debug for Seen {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Seen::Hello => "Seen::Hello",
            Seen::Start { .. } => "Seen::Start",
            Seen::Done { .. } => "Seen::Done",
            Seen::Failed { .. } => "Seen::Failed",
        })
    }
}

/// A request that has begun and not ended.
struct Pending {
    method: String,
    address: String,
}

/// The record of one tab's page.
pub struct Capture {
    nonce: String,
    state: State,
    hooked: bool,
    /// When the first request of the attempt began, and when anything last happened, in milliseconds from the arming.
    began: Option<u64>,
    last: u64,
    pending: BTreeMap<u32, Pending>,
    seen: u32,
    cancelled: u32,
    rows: Vec<Row>,
    left_out: u32,
}

impl Capture {
    /// A record that waits for the attempt: asked for by the person, for one tab, and carrying the word that only its own script knows.
    pub fn new(nonce: String) -> Capture {
        Capture { nonce, state: State::Armed, hooked: false, began: None, last: 0, pending: BTreeMap::new(), seen: 0, cancelled: 0, rows: Vec::new(), left_out: 0 }
    }

    pub fn nonce(&self) -> &str {
        &self.nonce
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Whether the script said that it is in place: only a record that was can say there were no failures.
    pub fn hooked(&self) -> bool {
        self.hooked
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// How many requests were seen begin, how many failed that did not fit, how many the page gave up itself, and how many had not ended when the record did.
    pub fn seen(&self) -> u32 {
        self.seen
    }

    pub fn left_out(&self) -> u32 {
        self.left_out
    }

    pub fn cancelled(&self) -> u32 {
        self.cancelled
    }

    pub fn unfinished(&self) -> usize {
        self.pending.len()
    }

    /// What the record found, once it has ended: none while it goes on.
    pub fn summary(&self) -> Option<Summary> {
        if self.state == State::Armed {
            return None;
        }
        Some(if !self.hooked {
            Summary::CouldNotBegin
        } else if !self.rows.is_empty() {
            Summary::Failed { failed: self.rows.len(), seen: self.seen }
        } else if self.seen == 0 {
            Summary::NothingSeen
        } else {
            Summary::NoFailures { seen: self.seen }
        })
    }

    fn end(&mut self, why: Stop) -> Option<Stop> {
        if self.state != State::Armed {
            return None;
        }
        self.state = State::Ended(why);
        Some(why)
    }

    /// The person ended it, or the page was left. None where it had ended already.
    pub fn stop(&mut self, why: Stop) -> Option<Stop> {
        self.end(why)
    }

    /// What a message of the page's script told, `now` being the milliseconds from the arming. Says why the record ended when it did. A message after the end is nothing.
    pub fn observe(&mut self, now: u64, seen: Seen) -> Option<Stop> {
        if self.state != State::Armed {
            return None;
        }
        match seen {
            Seen::Hello => self.hooked = true,
            Seen::Start { id, method, address } => {
                self.began.get_or_insert(now);
                self.last = now;
                self.seen = self.seen.saturating_add(1);
                if self.seen > MOST_SEEN {
                    return self.end(Stop::Full);
                }
                if self.pending.len() < MOST_PENDING {
                    self.pending.insert(id, Pending { method: method_of(&method), address: minimize(&address) });
                }
            }
            Seen::Done { id, status, to, took_ms } => {
                self.last = now;
                let began = self.pending.remove(&id);
                // 0 is an answer that the page may not read (a request made without the server's leave): it is no failure.
                if status >= 400 {
                    let to = to.map(|to| minimize(&to));
                    return self.row(began, Outcome::Status(status), to, took_ms);
                }
            }
            Seen::Failed { id, why, took_ms } => {
                self.last = now;
                let began = self.pending.remove(&id);
                match why {
                    Failure::Aborted => self.cancelled = self.cancelled.saturating_add(1),
                    Failure::Network => return self.row(began, Outcome::Failed(Why::Network), None, took_ms),
                    Failure::Timeout => return self.row(began, Outcome::Failed(Why::Timeout), None, took_ms),
                }
            }
        }
        None
    }

    fn row(&mut self, began: Option<Pending>, outcome: Outcome, to: Option<String>, took_ms: u32) -> Option<Stop> {
        if self.rows.len() >= MOST_ROWS {
            self.left_out = self.left_out.saturating_add(1);
            return self.end(Stop::Full);
        }
        // A request whose beginning was not followed (more were in flight than a record follows) is a row all the same, with nothing said of where it went.
        let (method, address) = began.map_or_else(|| ("?".to_string(), GAP.to_string()), |began| (began.method, began.address));
        let to = to.filter(|to| *to != address);
        self.rows.push(Row { method, address, to, outcome, took_ms });
        None
    }

    /// The clock went on to `now`: the record ends where the attempt is over, where it has gone on too long, where nothing began in time, or where the script never said it was in place.
    pub fn tick(&mut self, now: u64) -> Option<Stop> {
        if self.state != State::Armed {
            return None;
        }
        if !self.hooked && now >= HOOK_MS {
            return self.end(Stop::Unhooked);
        }
        match self.began {
            Some(began) if now.saturating_sub(began) >= ATTEMPT_MS => self.end(Stop::Expired),
            Some(_) => {
                let quiet = now.saturating_sub(self.last);
                if (self.pending.is_empty() && quiet >= QUIET_MS) || quiet >= LONG_QUIET_MS { self.end(Stop::Done) } else { None }
            }
            None if now >= LIFETIME_MS => self.end(Stop::Expired),
            None => None,
        }
    }
}

// ---- reading what the page's script says ------------------------------------------------------------------------------------------

/// A message of the page's script, if it is one that is meant for this record: it carries the record's own word, it is no longer than a message can be, and it says a thing that the record
/// knows. A page can post to the script's handler as the script does, so everything is looked at as a stranger's: the types, the sizes, the words.
pub fn decode(json: &str, nonce: &str) -> Option<Seen> {
    if json.len() > MOST_MESSAGE {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let object = value.as_object()?;
    if object.get("n")?.as_str()? != nonce {
        return None;
    }
    let id = || object.get("i").and_then(|id| id.as_u64()).and_then(|id| u32::try_from(id).ok());
    let took = || object.get("d").and_then(|took| took.as_u64()).map_or(0, |took| u32::try_from(took).unwrap_or(u32::MAX));
    match object.get("k")?.as_str()? {
        "h" => Some(Seen::Hello),
        "s" => Some(Seen::Start { id: id()?, method: object.get("m")?.as_str()?.to_string(), address: object.get("u")?.as_str()?.to_string() }),
        "e" => {
            let status = u16::try_from(object.get("s")?.as_u64()?).ok()?;
            let to = object.get("f").and_then(|to| to.as_str()).filter(|to| !to.is_empty()).map(str::to_string);
            Some(Seen::Done { id: id()?, status, to, took_ms: took() })
        }
        "x" => {
            let why = match object.get("w").and_then(|why| why.as_str()) {
                Some("timeout") => Failure::Timeout,
                Some("abort") => Failure::Aborted,
                _ => Failure::Network,
            };
            Some(Seen::Failed { id: id()?, why, took_ms: took() })
        }
        _ => None,
    }
}

/// The method as a row keeps it: letters only, in capitals, at most eight.
fn method_of(raw: &str) -> String {
    let method: String = raw.chars().filter(char::is_ascii_alphabetic).take(8).collect::<String>().to_ascii_uppercase();
    if method.is_empty() { "GET".to_string() } else { method }
}

// ---- making an address small ------------------------------------------------------------------------------------------------------

/// Whether a word is the kind that an address's scheme is.
fn plain_scheme(word: &str) -> bool {
    !word.is_empty() && word.len() <= 12 && word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
}

/// How often the escapes of a part are read. A server reads them once and a proxy or a script in front of it may read them again, so an address that was escaped twice (`%2540`) is still the address of a
/// person, and a part that has an escape left after this many is not a name of anything and cannot be told to the end (`undecided`).
const ESCAPE_ROUNDS: usize = 3;
/// What only an escape can put in a part of a path (`%2F`, `%5C`, `%3F`, `%23`, `%26`, `%3D`, `%3B`, `%40`, `%3A`): a part that holds one is an address, a query or a sign-in that was put in a part, and what it holds is not a name.
const DELIMITERS: [char; 9] = ['/', '\\', '?', '#', '&', '=', ';', '@', ':'];

/// A part of a path with its `%` escapes read once.
fn read_escapes_once(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |byte: u8| (byte as char).to_digit(16);
        if bytes[at] == b'%' && at + 2 < bytes.len() && let (Some(high), Some(low)) = (hex(bytes[at + 1]), hex(bytes[at + 2])) {
            out.push((high * 16 + low) as u8);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A part of a path with its `%` escapes read as often as they may be read (`ESCAPE_ROUNDS`), for the looks that tell a secret and a word that leads to one. What is shown is never this, only the part as it was or the gap.
fn read_escapes(part: &str) -> String {
    let mut read = read_escapes_once(part);
    for _ in 1..ESCAPE_ROUNDS {
        let again = read_escapes_once(&read);
        if again == read {
            break;
        }
        read = again;
    }
    read
}

/// Whether escapes put a delimiter in a part that the part did not have as it was written: it says more than one thing, as `a%2Freset` does.
fn escaped_delimiter(part: &str, read: &str) -> bool {
    DELIMITERS.iter().any(|delimiter| read.matches(*delimiter).count() > part.matches(*delimiter).count())
}

/// Whether a part of a path is a value and not a name: an address of a person, a key or token of the kinds that are signed or long, a long number, a `name=value` that is a parameter, an address or a query that
/// escapes put in a part, or too long to be a name of anything. `read` is the part as its escapes read (`read_escapes`): it is judged by what they say and not by how they are spelled.
fn sensitive_part(part: &str, read: &str) -> bool {
    escaped_delimiter(part, read)
        || read.contains(['@', '='])
        || opaque(read)
        || read.chars().count() > 40
        || (read.len() >= 7 && read.chars().all(|ch| ch.is_ascii_digit()))
        || (secret_name(read) && read.contains(':'))
}

/// Whether a part of a path cannot be told to the end, so that it may be a word that leads to a secret whatever it seems to say: escapes are left in it after the rounds that are read (`ESCAPE_ROUNDS`), or an
/// escape put a delimiter in it and a word that leads to a secret stands at its end (`x%2Freset`), which a proxy that reads the escape again takes for two parts. Nothing after such a part is kept (`minimize`).
fn undecided(part: &str, read: &str) -> bool {
    read_escapes_once(read) != read || (escaped_delimiter(part, read) && read.rsplit(DELIMITERS).find(|word| !word.is_empty()).is_some_and(secret_lead))
}

/// Whether a part of a path, as its escapes read, says that the part after it is a secret (`/reset/9f8a…`, `/invite/…`).
fn secret_lead(read: &str) -> bool {
    matches!(
        read.to_ascii_lowercase().as_str(),
        "token" | "tokens" | "secret" | "secrets" | "key" | "keys" | "apikey" | "password" | "passwords" | "reset" | "invite" | "invites" | "verify" | "confirm" | "activate" | "magic" | "unsubscribe" | "session" | "sessions" | "share" | "otp"
    )
}

/// An address as a record keeps it: scheme, host and port, and the path with every part that looks like a secret or a person left out, as the web view reads it (a backslash is a slash, an escape is what it
/// says), and a part that cannot be told to the end (`undecided`) is left out with all that follows it. The credentials before the host, the query, the fragment and the parameters that a part of the path may carry
/// (`;jsessionid=`) are dropped whole, and so is every character that shows nothing or turns the line round. An address that has no place in it (`blob:`, `data:`) is only its kind.
pub fn minimize(raw: &str) -> String {
    let one: String = graphemes::head(raw.trim(), 2048).chars().filter(|ch| !ch.is_control() && !wire::is_turning(*ch) && !wire::is_unseen(*ch)).collect();
    let Some(kind) = one.split_once(':').map(|(kind, _)| kind).filter(|kind| plain_scheme(kind)) else { return GAP.to_string() };
    // Only an address with a place in it (`scheme://host`) is more than its kind: `blob:https://x.test/id`, `data:`, `about:blank` are their kind and a gap.
    let Some(rest) = one[kind.len()..].strip_prefix("://") else { return format!("{}:{GAP}", kind.to_ascii_lowercase()) };
    let scheme = kind.to_ascii_lowercase();
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    // Whatever stands before the last `@` is the person's sign-in, and goes.
    let host = authority.rsplit('@').next().unwrap_or("").to_ascii_lowercase();
    if host.is_empty() {
        return format!("{scheme}://{GAP}");
    }
    let path = &tail[..tail.find(['?', '#']).unwrap_or(tail.len())];
    let mut kept: Vec<String> = Vec::new();
    let mut after_lead = false;
    for (n, part) in path.split(['/', '\\']).filter(|part| !part.is_empty()).enumerate() {
        if n >= MOST_SEGMENTS {
            kept.push(GAP.to_string());
            break;
        }
        // A part's parameters are not its name.
        let part = part.split(';').next().unwrap_or("");
        let read = read_escapes(part);
        // A part that cannot be told to the end may lead to a secret: it is left out, and so is all that comes after it.
        if undecided(part, &read) {
            kept.push(GAP.to_string());
            break;
        }
        let hide = after_lead || sensitive_part(part, &read);
        // A part that is only its parameters is no name to lead from, and it does not put an end to a lead before it.
        after_lead = secret_lead(&read) || (after_lead && part.is_empty());
        kept.push(if hide || part.is_empty() { GAP.to_string() } else { part.to_string() });
    }
    let address = format!("{scheme}://{host}/{}", kept.join("/"));
    let address = address.trim_end_matches('/').to_string();
    if address.chars().count() <= ADDRESS_MOST { address } else { format!("{}{GAP}", graphemes::head(&address, ADDRESS_MOST - 1)) }
}

// ---- what is said of a record -----------------------------------------------------------------------------------------------------

/// How a row ended, in the plain English that goes to an agent.
pub fn outcome_words(outcome: Outcome) -> String {
    match outcome {
        Outcome::Status(status) => format!("status {status}"),
        Outcome::Failed(Why::Network) => "no answer (network error or blocked)".to_string(),
        Outcome::Failed(Why::Timeout) => "no answer (timed out)".to_string(),
    }
}

/// The message that goes to the prompt of an agent for the rows that the person chose: what page it is, how many of the requests that were seen they are, one line for each row, and what the lines
/// are and are not. `page` is the address of the page, made small as every address is.
pub fn report(rows: &[&Row], page: &str, seen: u32) -> String {
    let mut text = format!("Failed requests recorded in the browser on {page} ({} of {seen} requests seen):\n", rows.len());
    for (n, row) in rows.iter().enumerate() {
        text.push_str(&format!("{}. {} {}: {}, {} ms", n + 1, row.method, row.address, outcome_words(row.outcome), row.took_ms));
        if let Some(to) = &row.to {
            text.push_str(&format!(" (after a redirect to {to})"));
        }
        text.push('\n');
    }
    text.push_str(
        "Addresses are cut to host and path: queries, fragments, credentials, bodies, headers and cookies were not recorded. Only the requests made by the page's own scripts (fetch and XMLHttpRequest) are covered.",
    );
    text
}

// ---- the script that is put into the page ------------------------------------------------------------------------------------------

/// The name of the handler that the script talks through, in the page's own world, on the Mac (`window.webkit.messageHandlers.cursioNet`). The web view of Windows has one channel from a page to its host
/// (`window.chrome.webview`), which has no name to register, so the script finds it there and speaks through it for the top frame only (the web view puts the script at the start of every frame).
pub const HANDLER: &str = "cursioNet";

/// The script that makes the record: it wraps `fetch` and `XMLHttpRequest` and tells the handler when a request begins and ends (a request's address, method, status, how it failed, and how long
/// it took, and nothing else: it reads no body, header or cookie, and the address leaves the page already cut to scheme, host and path). `nonce` is the word that every message carries; it is made of letters, digits and dashes, and an empty script comes back for
/// any other, so that it can never end the string it stands in. It is put at the start of every document that the tab loads while the record is armed, and run in the one that is there.
pub fn shim(nonce: &str) -> String {
    if nonce.is_empty() || !nonce.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
        return String::new();
    }
    SHIM.replace("__NONCE__", nonce)
}

/// The script that takes the record off the page again: its own wrappers are put back as they were, and it stops talking.
pub const UNSHIM: &str = "(function(){var g=window.__cursioNet;if(g&&g.off){try{g.off();}catch(e){}}})();";

const SHIM: &str = r#"(function () {
  var N = "__NONCE__";
  var G = window.__cursioNet;
  if (G && G.n === N) { return; }
  if (G && G.off) { try { G.off(); } catch (e) {} }
  var wk = window.webkit;
  var H = wk && wk.messageHandlers && wk.messageHandlers.cursioNet;
  if (!H) {
    var cw = window.chrome && window.chrome.webview;
    try { if (!cw || typeof cw.postMessage !== "function" || window.top !== window) { return; } } catch (e) { return; }
    H = cw;
  }
  var F = window.fetch, XO = XMLHttpRequest.prototype.open, XS = XMLHttpRequest.prototype.send;
  var seq = 0, sent = 0, MOST = 1200, live = true;
  var now = function () { return (window.performance && performance.now) ? performance.now() : Date.now(); };
  var cut = function (s) { s = String(s); return s.length > 1500 ? s.slice(0, 1500) : s; };
  var abs = function (u) {
    try {
      var a = new URL(String(u), document.baseURI);
      if (a.protocol !== "http:" && a.protocol !== "https:" && a.protocol !== "ws:" && a.protocol !== "wss:") { return a.protocol; }
      return cut(a.protocol + "//" + a.host + a.pathname);
    } catch (e) { return ""; }
  };
  var post = function (o) {
    if (!live || sent >= MOST) { return; }
    sent++;
    try { o.n = N; H.postMessage(JSON.stringify(o)); } catch (e) {}
  };
  var meta = new WeakMap();
  if (F) {
    window.fetch = function (input, init) {
      var id = ++seq, t = now(), m = "GET", u = "";
      try {
        var r = (typeof Request !== "undefined" && input instanceof Request) ? input : null;
        u = abs(r ? r.url : input);
        m = String((init && init.method) || (r && r.method) || "GET").toUpperCase();
      } catch (e) {}
      post({ k: "s", i: id, m: m, u: u });
      var p = F.apply(this, arguments);
      try {
        p.then(function (res) {
          post({ k: "e", i: id, s: res.status, f: (res.redirected && res.url) ? abs(res.url) : "", d: Math.round(now() - t) });
        }, function (err) {
          post({ k: "x", i: id, w: (err && err.name === "AbortError") ? "abort" : "net", d: Math.round(now() - t) });
        });
      } catch (e) {}
      return p;
    };
  }
  XMLHttpRequest.prototype.open = function (m, u) {
    try { meta.set(this, { m: String(m).toUpperCase(), u: abs(u) }); } catch (e) {}
    return XO.apply(this, arguments);
  };
  XMLHttpRequest.prototype.send = function () {
    var c = meta.get(this), x = this;
    if (c && !c.sent) {
      c.sent = true;
      var id = ++seq, t = now(), why = "";
      post({ k: "s", i: id, m: c.m, u: c.u });
      x.addEventListener("timeout", function () { why = "timeout"; });
      x.addEventListener("abort", function () { why = "abort"; });
      x.addEventListener("loadend", function () {
        var d = Math.round(now() - t);
        if (x.status === 0) { post({ k: "x", i: id, w: why || "net", d: d }); }
        else { post({ k: "e", i: id, s: x.status, f: (x.responseURL && abs(x.responseURL) !== c.u) ? abs(x.responseURL) : "", d: d }); }
      });
    }
    return XS.apply(this, arguments);
  };
  var me = { n: N, off: function () {
    live = false;
    if (F && window.fetch !== F) { window.fetch = F; }
    XMLHttpRequest.prototype.open = XO;
    XMLHttpRequest.prototype.send = XS;
    try { delete window.__cursioNet; } catch (e) { window.__cursioNet = undefined; }
  } };
  try { Object.defineProperty(window, "__cursioNet", { value: me, configurable: true }); } catch (e) { window.__cursioNet = me; }
  post({ k: "h" });
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    const NONCE: &str = "cp-0123456789abcdef";

    fn start(capture: &mut Capture, now: u64, id: u32, method: &str, address: &str) -> Option<Stop> {
        capture.observe(now, Seen::Start { id, method: method.to_string(), address: address.to_string() })
    }

    fn done(capture: &mut Capture, now: u64, id: u32, status: u16, to: Option<&str>) -> Option<Stop> {
        capture.observe(now, Seen::Done { id, status, to: to.map(str::to_string), took_ms: 120 })
    }

    /// A record whose script has said it is in place.
    fn hooked() -> Capture {
        let mut capture = Capture::new(NONCE.to_string());
        capture.observe(5, Seen::Hello);
        capture
    }

    #[test]
    fn an_address_is_cut_to_scheme_host_and_path_and_nothing_a_person_could_hold_stays() {
        assert_eq!(minimize("https://user:p%40ss@API.Example.com:8443/v1/items?token=abc&x=1#frag"), "https://api.example.com:8443/v1/items");
        assert_eq!(minimize("http://localhost:3000/"), "http://localhost:3000");
        assert_eq!(minimize("https://example.com"), "https://example.com");
        assert_eq!(minimize("https://example.com/a/b/?q=1"), "https://example.com/a/b");
        // The credentials go even where the address is odd.
        assert_eq!(minimize("https://a:b@c@host.test/x"), "https://host.test/x");
        assert_eq!(minimize("https://:@/x"), "https://\u{2026}");
    }

    #[test]
    fn the_parts_of_a_path_that_look_like_keys_ids_or_people_are_left_out() {
        assert_eq!(minimize("https://x.test/v1/items/8f3a2b1c9d4e5f6a7b8c9d0e1f2a3b4c/edit"), "https://x.test/v1/items/\u{2026}/edit");
        assert_eq!(minimize("https://x.test/files/123e4567-e89b-12d3-a456-426614174000"), "https://x.test/files/\u{2026}");
        assert_eq!(minimize("https://x.test/a/eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig12345678901234"), "https://x.test/a/\u{2026}");
        assert_eq!(minimize("https://x.test/users/jane%40example.com/profile"), "https://x.test/users/\u{2026}/profile");
        assert_eq!(minimize("https://x.test/users/jane@example.com"), "https://x.test/users/\u{2026}");
        assert_eq!(minimize("https://x.test/phone/14155550123/call"), "https://x.test/phone/\u{2026}/call");
        // What is a name stays a name: short numbers, words, versions.
        assert_eq!(minimize("https://x.test/orders/42/lines/7"), "https://x.test/orders/42/lines/7");
        assert_eq!(minimize("https://x.test/api/v2/auth/login"), "https://x.test/api/v2/auth/login");
        // A word that says a secret follows leaves the next part out, whatever it looks like.
        assert_eq!(minimize("https://x.test/reset/abc"), "https://x.test/reset/\u{2026}");
        assert_eq!(minimize("https://x.test/api/invite/xyz/accept"), "https://x.test/api/invite/\u{2026}/accept");
        assert_eq!(minimize("https://x.test/Token/abc/next"), "https://x.test/Token/\u{2026}/next");
        // A part's own parameters are not kept, and a part that is too long to be a name is not.
        assert_eq!(minimize("https://x.test/a;jsessionid=XYZ/b"), "https://x.test/a/b");
        let long = "n".repeat(41);
        assert_eq!(minimize(&format!("https://x.test/{long}/z")), "https://x.test/\u{2026}/z");
    }

    #[test]
    fn a_path_is_judged_by_what_its_escapes_say_and_not_by_how_they_are_spelled() {
        let secret = "S3CR3T";
        // A word that says a secret follows leads to it, spelled with escapes or not.
        assert_eq!(minimize(&format!("https://x.test/%72eset/{secret}/done")), "https://x.test/%72eset/\u{2026}/done");
        assert_eq!(minimize(&format!("https://x.test/Re%53et/{secret}")), "https://x.test/Re%53et/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api/%74oken/{secret}")), "https://x.test/api/%74oken/\u{2026}");
        // An address of a person that was escaped twice or three times is still one; a part that is escaped more than that is no name.
        assert_eq!(minimize("https://x.test/users/jane%2540example.com/profile"), "https://x.test/users/\u{2026}/profile");
        assert_eq!(minimize("https://x.test/users/jane%252540example.com"), "https://x.test/users/\u{2026}");
        assert_eq!(minimize("https://x.test/users/jane%25252540example.com"), "https://x.test/users/\u{2026}");
        // What an escape puts in a part (a slash, a query, a fragment, a parameter, a sign-in) is an address, a query or a sign-in that was put in it, and it is no name whatever its words are.
        for hidden in [
            format!("a%2Freset%2F{secret}"),
            format!("user%2F42%2Fapikey%2F{secret}"),
            format!("p%3Fcode%3D{secret}"),
            format!("p%23code%3D{secret}"),
            format!("a%3Bsid%3D{secret}"),
            format!("login%26pass%3D{secret}"),
            format!("https%3A%2F%2Fapp.test%2Fcb%3Fcode%3D{secret}"),
            format!("u%3A{secret}%40host"),
        ] {
            assert_eq!(minimize(&format!("https://x.test/v1/{hidden}/end")), "https://x.test/v1/\u{2026}/end", "{hidden}");
        }
        // A `name=value` in a part is a parameter, and no name either.
        assert_eq!(minimize(&format!("https://x.test/p/code={secret}/x")), "https://x.test/p/\u{2026}/x");
        // What is a name stays a name, escapes and all.
        assert_eq!(minimize("https://x.test/files/my%20file%281%29.txt"), "https://x.test/files/my%20file%281%29.txt");
        assert_eq!(minimize("https://x.test/caf%C3%A9/a%2Bb"), "https://x.test/caf%C3%A9/a%2Bb");
        assert_eq!(minimize("https://x.test/v1/models/gpt-4:generate"), "https://x.test/v1/models/gpt-4:generate");
    }

    #[test]
    fn a_backslash_is_a_slash_and_a_part_of_parameters_does_not_end_a_lead_and_what_shows_nothing_is_not_kept() {
        let secret = "S3CR3T";
        // The web view reads `\` as `/`, and so does the record: no secret hides behind one.
        assert_eq!(minimize(&format!("https://x.test\\reset\\{secret}")), "https://x.test/reset/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api\\invite\\{secret}\\accept")), "https://x.test/api/invite/\u{2026}/accept");
        // A part that is only parameters, or nothing, stands between a word that leads and what it leads to, and is no end of the lead.
        assert_eq!(minimize(&format!("https://x.test/reset/;x=1/{secret}")), "https://x.test/reset/\u{2026}/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/reset//{secret}")), "https://x.test/reset/\u{2026}");
        // What turns a line round or shows nothing is not kept, so that what a row says is what is there.
        assert_eq!(minimize("https://x.test/a\u{202e}fdp.exe"), "https://x.test/afdp.exe");
        assert_eq!(minimize(&format!("https://x.test/res\u{200b}et/{secret}")), "https://x.test/reset/\u{2026}");
    }

    #[test]
    fn a_part_with_an_escape_left_after_the_rounds_that_are_read_may_lead_to_a_secret_and_leaves_out_all_that_follows_it() {
        let secret = "S3CR3T";
        // `reset` with its first letter escaped once, twice, three times (read to the end, so a word that leads) and four and five times (not read to the end).
        assert_eq!(minimize(&format!("https://x.test/api/%72eset/{secret}/done")), "https://x.test/api/%72eset/\u{2026}/done");
        assert_eq!(minimize(&format!("https://x.test/api/%2572eset/{secret}/done")), "https://x.test/api/%2572eset/\u{2026}/done");
        assert_eq!(minimize(&format!("https://x.test/api/%252572eset/{secret}/done")), "https://x.test/api/%252572eset/\u{2026}/done");
        assert_eq!(minimize(&format!("https://x.test/api/%25252572eset/{secret}/done")), "https://x.test/api/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api/%2525252572eset/{secret}/done")), "https://x.test/api/\u{2026}");
        // The parts before it are kept, and it may stand first.
        assert_eq!(minimize(&format!("https://x.test/api/v1/%25252572eset/{secret}")), "https://x.test/api/v1/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/%25252572eset/{secret}")), "https://x.test/\u{2026}");
        // What it says is not asked: a part that is escaped too often to be read may be anything, a name that is no lead too.
        assert_eq!(minimize(&format!("https://x.test/v1/a%25252541b/{secret}/done")), "https://x.test/v1/\u{2026}");
        // A separator that is escaped too often to be read is no better.
        assert_eq!(minimize(&format!("https://x.test/api/x%2525252Freset/{secret}/done")), "https://x.test/api/\u{2026}");
        // Reading is bounded, and a part that is escaped without end costs no more than one that is escaped a little too often.
        let deep = format!("%{}72eset", "25".repeat(300));
        assert_eq!(minimize(&format!("https://x.test/api/{deep}/{secret}/done")), "https://x.test/api/\u{2026}");
    }

    #[test]
    fn an_escaped_separator_that_ends_a_part_with_a_word_that_leads_to_a_secret_leaves_out_all_that_follows_it() {
        let secret = "S3CR3T";
        // Read once, a proxy takes the part for two: `x` and `reset`, and what comes next is the secret.
        assert_eq!(minimize(&format!("https://x.test/api/x%2Freset/{secret}/done")), "https://x.test/api/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api/x%5Ctoken/{secret}/done")), "https://x.test/api/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api/x%252Fkey/{secret}/done")), "https://x.test/api/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api/p%3Ftoken/{secret}/done")), "https://x.test/api/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api/p%3Dkey/{secret}/done")), "https://x.test/api/\u{2026}");
        // The word may stand first, or be followed by the separator.
        assert_eq!(minimize(&format!("https://x.test/api/%2Freset/{secret}/done")), "https://x.test/api/\u{2026}");
        assert_eq!(minimize(&format!("https://x.test/api/reset%2F/{secret}/done")), "https://x.test/api/\u{2026}");
        // Where the word does not end the part, what it leads to is in the part, which is left out whole, and what comes after the part is a part of its own.
        assert_eq!(minimize(&format!("https://x.test/api/a%2Freset%2F{secret}/done")), "https://x.test/api/\u{2026}/done");
        assert_eq!(minimize("https://x.test/api/a%2Fb/done"), "https://x.test/api/\u{2026}/done");
    }

    #[test]
    fn the_public_parts_of_a_path_are_kept_whole_with_what_follows_them_whatever_their_escapes() {
        // Names, versions, numbers and a part with a colon of its own.
        assert_eq!(minimize("https://x.test/v1/models/gpt-4:generate/items/42/next"), "https://x.test/v1/models/gpt-4:generate/items/42/next");
        assert_eq!(minimize("https://x.test/docs/guide/install/linux"), "https://x.test/docs/guide/install/linux");
        // Escapes that are read to a name: a space, a bracket, a letter with an accent, a plus.
        assert_eq!(minimize("https://x.test/files/my%20file%281%29.txt/next"), "https://x.test/files/my%20file%281%29.txt/next");
        assert_eq!(minimize("https://x.test/caf%C3%A9/a%2Bb/next"), "https://x.test/caf%C3%A9/a%2Bb/next");
        assert_eq!(minimize("https://x.test/100%25/next"), "https://x.test/100%25/next");
        // A word that leads, spelled with escapes that are read to the end, still leads to the next part and no further.
        assert_eq!(minimize("https://x.test/%72eset/S3CR3T/next"), "https://x.test/%72eset/\u{2026}/next");
    }

    #[test]
    fn an_address_with_no_place_in_it_is_only_its_kind_and_the_rest_is_a_gap() {
        assert_eq!(minimize("data:text/plain;base64,QUJD"), "data:\u{2026}");
        assert_eq!(minimize("blob:https://x.test/0b6f3f66-aaaa-bbbb-cccc-0123456789ab"), "blob:\u{2026}");
        assert_eq!(minimize("about:blank"), "about:\u{2026}");
        assert_eq!(minimize("/relative/path?x=1"), "\u{2026}");
        assert_eq!(minimize(""), "\u{2026}");
        assert_eq!(minimize("1 2 3://x"), "\u{2026}");
    }

    #[test]
    fn what_is_cut_is_cut_in_lines_of_a_reasonable_length_and_in_parts_of_a_reasonable_number() {
        let deep = format!("https://x.test/{}", ["a"; 20].join("/"));
        let said = minimize(&deep);
        assert!(said.ends_with("/\u{2026}"), "{said}");
        assert_eq!(said.matches('/').count(), 3 + MOST_SEGMENTS, "the scheme's two, the host's one, the parts kept between their own and one gap");
        let wide = format!("https://x.test/{}", "w".repeat(35).repeat(1) + "/" + &"v".repeat(35) + "/" + &"u".repeat(35) + "/" + &"t".repeat(35));
        assert!(minimize(&wide).chars().count() <= ADDRESS_MOST, "{}", minimize(&wide));
        // A line a megabyte long costs no more than one that is short, and carries nothing of its end.
        let huge = format!("https://x.test/{}?token=SECRET", "q".repeat(1_000_000));
        let said = minimize(&huge);
        assert!(said.chars().count() <= ADDRESS_MOST && !said.contains("SECRET"), "{said}");
    }

    #[test]
    fn nothing_that_was_planted_in_an_address_comes_out_of_it() {
        let secret = "S3CR3T";
        let hostile = [
            format!("https://a.test/p?token={secret}"),
            format!("https://a.test/p#access_token={secret}"),
            format!("https://u:{secret}@a.test/p"),
            format!("https://{secret}:x@a.test/p"),
            format!("https://a.test/p;sid={secret}"),
            format!("https://a.test/reset/{secret}"),
            format!("https://a.test/p/{secret}@mail.test"),
            format!("https://a.test/p?next=https%3A%2F%2Fb.test%2F%3Fcode%3D{secret}"),
            format!("https://a.test/p\n?x={secret}"),
            format!("https://a.test\\@evil.test/p?x={secret}"),
        ];
        for raw in &hostile {
            let said = minimize(raw);
            assert!(!said.contains(secret), "{raw} -> {said}");
            assert!(!said.contains(['?', '#', '=', '@']), "{raw} -> {said}");
        }
    }

    #[test]
    fn a_message_of_the_script_is_read_when_it_carries_the_word_and_is_a_thing_the_record_knows_and_no_other() {
        let said = |json: &str| decode(json, NONCE);
        assert!(matches!(said(r#"{"n":"cp-0123456789abcdef","k":"h"}"#), Some(Seen::Hello)));
        assert!(matches!(said(r#"{"n":"cp-0123456789abcdef","k":"s","i":3,"m":"get","u":"https://a.test/x"}"#), Some(Seen::Start { id: 3, .. })));
        assert!(matches!(said(r#"{"n":"cp-0123456789abcdef","k":"e","i":3,"s":404,"f":"","d":50}"#), Some(Seen::Done { id: 3, status: 404, to: None, took_ms: 50 })));
        assert!(matches!(said(r#"{"n":"cp-0123456789abcdef","k":"x","i":4,"w":"timeout","d":9}"#), Some(Seen::Failed { id: 4, why: Failure::Timeout, took_ms: 9 })));
        assert!(matches!(said(r#"{"n":"cp-0123456789abcdef","k":"x","i":4,"w":"abort"}"#), Some(Seen::Failed { why: Failure::Aborted, .. })));
        assert!(matches!(said(r#"{"n":"cp-0123456789abcdef","k":"x","i":4,"w":"whatever"}"#), Some(Seen::Failed { why: Failure::Network, .. })));
        // A stranger's messages: no word, another word, no kind, a kind that is not known, a number that is not one, a status that no status is, text that is not a message.
        assert!(said(r#"{"k":"h"}"#).is_none());
        assert!(said(r#"{"n":"cp-other","k":"h"}"#).is_none());
        assert!(said(r#"{"n":"cp-0123456789abcdef"}"#).is_none());
        assert!(said(r#"{"n":"cp-0123456789abcdef","k":"z"}"#).is_none());
        assert!(said(r#"{"n":"cp-0123456789abcdef","k":"s","i":"3","m":"GET","u":"x"}"#).is_none());
        assert!(said(r#"{"n":"cp-0123456789abcdef","k":"e","i":3,"s":70000}"#).is_none());
        assert!(said(r#"{"n":"cp-0123456789abcdef","k":"e","i":-1,"s":200}"#).is_none());
        assert!(said("not json").is_none());
        assert!(said("[1,2]").is_none());
        // A message that is longer than a message can be is not parsed at all.
        let big = format!(r#"{{"n":"{NONCE}","k":"s","i":1,"m":"GET","u":"{}"}}"#, "a".repeat(MOST_MESSAGE));
        assert!(said(&big).is_none());
    }

    #[test]
    fn what_a_message_says_of_a_request_is_never_in_what_is_written_of_the_message() {
        let seen = decode(&format!(r#"{{"n":"{NONCE}","k":"s","i":1,"m":"GET","u":"https://a.test/x?token=S3CR3T"}}"#), NONCE).expect("a message");
        assert!(!format!("{seen:?}").contains("S3CR3T"), "a line of a log may say the kind of a message and not its address");
    }

    #[test]
    fn a_failed_request_is_a_row_with_the_address_made_small_and_a_request_that_went_well_is_only_counted() {
        let mut capture = hooked();
        start(&mut capture, 100, 1, "get", "https://api.test/v1/items?token=S3CR3T");
        start(&mut capture, 110, 2, "post", "https://api.test/v1/login#frag");
        start(&mut capture, 120, 3, "GET", "https://api.test/ok");
        done(&mut capture, 200, 3, 200, None);
        done(&mut capture, 210, 1, 404, None);
        capture.observe(220, Seen::Failed { id: 2, why: Failure::Network, took_ms: 55 });
        assert_eq!(capture.seen(), 3);
        assert_eq!(
            capture.rows(),
            [
                Row { method: "GET".to_string(), address: "https://api.test/v1/items".to_string(), to: None, outcome: Outcome::Status(404), took_ms: 120 },
                Row { method: "POST".to_string(), address: "https://api.test/v1/login".to_string(), to: None, outcome: Outcome::Failed(Why::Network), took_ms: 55 },
            ]
        );
        // The statuses that are not failures: an answer, an answer that the page may not read, and a request that the page gave up.
        start(&mut capture, 300, 4, "GET", "https://api.test/a");
        start(&mut capture, 300, 5, "GET", "https://api.test/b");
        done(&mut capture, 310, 4, 304, None);
        done(&mut capture, 310, 5, 0, None);
        start(&mut capture, 320, 6, "GET", "https://api.test/c");
        capture.observe(330, Seen::Failed { id: 6, why: Failure::Aborted, took_ms: 3 });
        assert_eq!(capture.rows().len(), 2);
        assert_eq!(capture.cancelled(), 1);
    }

    #[test]
    fn a_redirect_is_a_row_with_where_it_ended_made_as_small_and_the_private_values_of_both_ends_are_gone() {
        let mut capture = hooked();
        start(&mut capture, 100, 1, "GET", "https://app.test/login?next=/home&code=ABC123");
        done(&mut capture, 150, 1, 404, Some("https://auth.test/cb/9f8a7b6c5d4e3f2a1b0c9d8e7f6a5b4c?code=S3CR3T&state=xyz#f"));
        assert_eq!(capture.rows().len(), 1);
        let row = &capture.rows()[0];
        assert_eq!(row.address, "https://app.test/login");
        assert_eq!(row.to.as_deref(), Some("https://auth.test/cb/\u{2026}"));
        let all = format!("{row:?}");
        for planted in ["ABC123", "S3CR3T", "xyz", "9f8a7b6c", "next=", "code="] {
            assert!(!all.contains(planted), "{planted} is in {all}");
        }
        // A redirect to the same place is no redirect.
        start(&mut capture, 200, 2, "GET", "https://app.test/a?x=1");
        done(&mut capture, 210, 2, 500, Some("https://app.test/a?x=2"));
        assert_eq!(capture.rows()[1].to, None);
    }

    #[test]
    fn a_failure_whose_beginning_was_not_followed_is_still_a_row_that_says_nothing_of_where_it_went() {
        let mut capture = hooked();
        done(&mut capture, 100, 99, 500, None);
        assert_eq!(capture.rows()[0].method, "?");
        assert_eq!(capture.rows()[0].address, "\u{2026}");
    }

    #[test]
    fn the_record_ends_when_the_requests_go_quiet_and_not_before_and_not_while_one_is_in_flight() {
        let mut capture = hooked();
        assert_eq!(capture.tick(1_000), None, "nothing began: the person is still getting ready");
        start(&mut capture, 1_500, 1, "GET", "https://api.test/a");
        assert_eq!(capture.tick(1_600), None);
        assert_eq!(capture.tick(1_500 + QUIET_MS + 100), None, "a request is in flight: the attempt is not over");
        done(&mut capture, 4_000, 1, 500, None);
        assert_eq!(capture.tick(4_000 + QUIET_MS - 1), None);
        assert_eq!(capture.tick(4_000 + QUIET_MS), Some(Stop::Done));
        assert_eq!(capture.state(), State::Ended(Stop::Done));
        assert_eq!(capture.tick(60_000), None, "it ends once");
        assert_eq!(capture.rows().len(), 1, "what it found is kept");
    }

    #[test]
    fn a_request_that_never_ends_does_not_keep_the_record_for_ever() {
        let mut capture = hooked();
        start(&mut capture, 1_000, 1, "GET", "https://api.test/stream");
        assert_eq!(capture.tick(1_000 + LONG_QUIET_MS - 1), None);
        assert_eq!(capture.tick(1_000 + LONG_QUIET_MS), Some(Stop::Done));
        assert_eq!(capture.unfinished(), 1, "the record says that one had not ended");
        // And a page that keeps making requests is followed only so long.
        let mut busy = hooked();
        for n in 0..40u32 {
            start(&mut busy, 1_000 + u64::from(n) * 900, n, "GET", "https://api.test/poll");
            done(&mut busy, 1_050 + u64::from(n) * 900, n, 200, None);
        }
        assert_eq!(busy.tick(1_000 + ATTEMPT_MS), Some(Stop::Expired));
    }

    #[test]
    fn a_record_that_sees_nothing_ends_after_its_lifetime_and_says_that_nothing_began() {
        let mut capture = hooked();
        assert_eq!(capture.tick(LIFETIME_MS - 1), None);
        assert_eq!(capture.tick(LIFETIME_MS), Some(Stop::Expired));
        assert_eq!(capture.seen(), 0);
        assert!(capture.hooked());
    }

    #[test]
    fn a_script_that_never_said_it_was_in_place_ends_the_record_as_unhooked_and_no_request_makes_it_less_so() {
        let mut capture = Capture::new(NONCE.to_string());
        assert_eq!(capture.tick(HOOK_MS - 1), None);
        assert_eq!(capture.tick(HOOK_MS), Some(Stop::Unhooked));
        assert!(!capture.hooked(), "a record that was never in place may not say that there were no failures");
        // The word of a script that comes late is no longer heard.
        assert_eq!(capture.observe(HOOK_MS + 1, Seen::Hello), None);
        assert!(!capture.hooked());
    }

    #[test]
    fn the_person_or_the_page_ending_it_ends_it_once_and_what_comes_after_is_nothing() {
        let mut capture = hooked();
        start(&mut capture, 100, 1, "GET", "https://api.test/a");
        assert_eq!(capture.stop(Stop::Stopped), Some(Stop::Stopped));
        assert_eq!(capture.stop(Stop::Left), None);
        assert_eq!(capture.state(), State::Ended(Stop::Stopped));
        done(&mut capture, 200, 1, 500, None);
        start(&mut capture, 210, 2, "GET", "https://api.test/b");
        assert_eq!((capture.rows().len(), capture.seen()), (0, 1), "nothing that happens after the end is collected");
    }

    #[test]
    fn a_record_that_is_given_too_much_keeps_what_fits_and_ends_full() {
        let mut capture = hooked();
        let mut ended = None;
        for n in 0..(MOST_ROWS as u32 + 5) {
            start(&mut capture, 100, n, "GET", "https://api.test/x");
            ended = ended.or(done(&mut capture, 110, n, 500, None));
        }
        assert_eq!(ended, Some(Stop::Full));
        assert_eq!(capture.rows().len(), MOST_ROWS);
        assert_eq!(capture.left_out(), 1);

        let mut many = hooked();
        let mut ended = None;
        for n in 0..(MOST_SEEN + 10) {
            ended = ended.or(start(&mut many, 100, n, "GET", "https://api.test/x"));
        }
        assert_eq!(ended, Some(Stop::Full));
        assert!(many.unfinished() <= MOST_PENDING, "what is followed at once is bounded: {}", many.unfinished());
    }

    #[test]
    fn an_ended_record_says_no_failures_only_when_it_was_in_the_page_and_saw_requests() {
        let mut capture = hooked();
        assert_eq!(capture.summary(), None, "it says nothing while it goes on");
        capture.stop(Stop::Stopped);
        assert_eq!(capture.summary(), Some(Summary::NothingSeen), "a page that made no request is not a page whose requests all went well");

        let mut well = hooked();
        start(&mut well, 100, 1, "GET", "https://api.test/a");
        done(&mut well, 110, 1, 200, None);
        well.stop(Stop::Done);
        assert_eq!(well.summary(), Some(Summary::NoFailures { seen: 1 }));

        let mut found = hooked();
        start(&mut found, 100, 1, "GET", "https://api.test/a");
        done(&mut found, 110, 1, 500, None);
        found.stop(Stop::Done);
        assert_eq!(found.summary(), Some(Summary::Failed { failed: 1, seen: 1 }));

        // A script that never said it was in place leaves nothing to say, and may not say that there was nothing wrong, whatever else came.
        let mut blind = Capture::new(NONCE.to_string());
        blind.tick(HOOK_MS);
        assert_eq!(blind.summary(), Some(Summary::CouldNotBegin));
    }

    #[test]
    fn the_method_is_letters_in_capitals_and_never_longer_than_eight() {
        assert_eq!(method_of("get"), "GET");
        assert_eq!(method_of("p0st/../"), "PST");
        assert_eq!(method_of("averyveryveryverylongmethod"), "AVERYVER");
        assert_eq!(method_of(""), "GET");
        assert_eq!(method_of("123"), "GET");
    }

    #[test]
    fn the_message_for_a_prompt_has_only_the_rows_that_were_chosen_and_says_what_the_lines_are() {
        let mut capture = hooked();
        start(&mut capture, 100, 1, "GET", "https://api.test/v1/items?token=S3CR3T");
        start(&mut capture, 100, 2, "POST", "https://api.test/v1/login");
        done(&mut capture, 150, 1, 404, Some("https://other.test/gone?code=S3CR3T"));
        capture.observe(160, Seen::Failed { id: 2, why: Failure::Timeout, took_ms: 30_000 });
        let chosen = [&capture.rows()[1]];
        let said = report(&chosen, "https://app.test/dashboard", capture.seen());
        assert!(said.starts_with("Failed requests recorded in the browser on https://app.test/dashboard (1 of 2 requests seen):\n1. POST https://api.test/v1/login: no answer (timed out), 30000 ms\n"), "{said}");
        assert!(!said.contains("items") && !said.contains("S3CR3T"), "a row that was not chosen is not in the message: {said}");
        assert!(said.contains("Only the requests made by the page's own scripts"), "{said}");
        let both = [&capture.rows()[0], &capture.rows()[1]];
        let said = report(&both, "https://app.test/dashboard", 2);
        assert!(said.contains("1. GET https://api.test/v1/items: status 404, 120 ms (after a redirect to https://other.test/gone)\n2. POST"), "{said}");
        assert!(!said.contains("S3CR3T"), "{said}");
    }

    #[test]
    fn the_script_carries_the_word_only_when_the_word_is_one_that_cannot_end_the_string_it_stands_in() {
        let script = shim(NONCE);
        assert!(script.contains(&format!("var N = \"{NONCE}\";")));
        assert!(!script.contains("__NONCE__"));
        assert!(script.contains(HANDLER), "it talks through the handler that the host registers");
        for bad in ["", "a\"b", "a'b", "a\\b", "a b", "a\nb", "a;b", "a</script>"] {
            assert_eq!(shim(bad), "", "{bad:?}");
        }
        // It reads no body, header or cookie of a request.
        for never in ["cookie", "headers", ".text()", ".json()", ".blob()", "responseText", "getAllResponseHeaders", "getResponseHeader", "setRequestHeader", "body"] {
            assert!(!script.contains(never), "the script has no use for {never}");
        }
        // The address leaves the page without its query, fragment or credentials, so the whole `href` is never read.
        assert!(!script.contains(".href"), "the address is cut in the page, before it speaks");
    }

    #[test]
    fn the_script_talks_through_the_channel_of_the_web_view_that_it_is_put_in_and_says_nothing_from_a_frame_of_the_page() {
        let script = shim(NONCE);
        let mac = script.find("window.webkit").expect("the Mac's channel is looked for");
        let windows = script.find("window.chrome.webview").expect("the channel of the web view of Windows is looked for");
        assert!(mac < windows, "the Mac's channel is looked for first, so that what the script does there is what it did");
        assert!(script.contains("H.postMessage(JSON.stringify(o))"), "either channel is told one string, the message as JSON");
        // The web view of Windows puts the script at the start of every frame of the page, and only the top document's requests are the tab's (the Mac's script is put in the main frame only).
        let top = script.find("window.top !== window").expect("a frame that is not the top one is left out");
        assert!(top > windows && script[top..].contains("return;"), "the frame's script ends before it wraps anything");
        assert!(top < script.find("XMLHttpRequest.prototype.open").expect("it wraps the requests"), "and it ends before the requests are wrapped");
        assert!(!UNSHIM.contains("chrome") && !UNSHIM.contains("webkit"), "taking the script off needs no channel: it only stops what the script said");
    }
}

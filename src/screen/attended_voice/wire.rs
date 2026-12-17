//! The boundary's own words: a request read strictly, an answer written whole.
//!
//! A request is one JSON object of version 1 with the words (`utterance`) and the host's facts (`host`, the key that the controller of the boundary also keeps for the
//! host alone). The facts are the Thread, who is speaking, the host's clock, the lease the controller holds for the Thread (as `LeaseFacts` of the boundary), the
//! microphone's own (`voice`: what is listened to, and what the host knows besides: whether the agent is working the window, whether steps are kept to repeat, and the one step
//! that waits for a yes) and the last look at the window (`seen`). The words are the one thing that is not trusted: nothing of them is believed but their letters.
//! A key that is not one of those is refused, and so is a key that would carry a grant, an identity or a claim of who is asking, wherever it is, and so is a request of
//! the boundary itself (an `op`, a `selector`, an `action`): this door takes words and gives requests, and does not take them.

use super::context::{Authority, Context, Kind, Lease, Pending, Said, Scope, Seen, Source};
use super::decide::{self, Decision, Why};
use serde_json::{Map, Value, json};

/// The version of the boundary this adapter speaks. Any other is refused.
const VERSION: u64 = 1;

/// The most characters of an opaque word, as the boundary has it.
const MOST_ID: usize = 128;
/// The longest utterance it takes, in bytes. A longer one is no command, and what is not read is not kept either.
const MOST_TEXT: usize = 4_096;

/// What may stand at the top of a request, in the host's facts, in a lease, in the microphone's facts, in a look, and in the words.
const TOP_KEYS: &[&str] = &["v", "utterance", "host"];
const HOST_KEYS: &[&str] = &["thread", "caller", "now_ms", "lease", "voice", "seen"];
const LEASE_KEYS: &[&str] = &["id", "thread", "window", "generation", "frame", "scope", "authority", "left_ms", "paused"];
const VOICE_KEYS: &[&str] = &["capture", "latest", "working", "can_replay", "pending"];
const PENDING_KEYS: &[&str] = &["selector", "action", "previewed"];
/// The keys of a selector of the boundary that name an element by what it is. A place on the screen is none of them.
const SELECTOR_KEYS: &[&str] = &["ref", "role", "name", "within", "nth"];
/// The kinds of one action of the boundary: only the kind is kept here, and what would be typed or pressed is not.
const ACTION_KINDS: &[&str] = &["click", "type", "key", "scroll", "focus"];
/// The longest selector that is kept for pointing, in bytes of its JSON.
const MOST_SELECTOR: usize = 2_000;
const SEEN_KEYS: &[&str] = &["frame", "tree"];
const SAID_KEYS: &[&str] = &["kind", "text", "source", "capture", "seq", "at_ms"];

/// The keys of a request of the boundary: what an agent asks with, and this door does not take.
const REQUEST_KEYS: &[&str] = &["op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope", "recipe"];
/// Keys that would carry a grant, an identity or a claim of who is asking.
const CLAIM_KEYS: &[&str] = &["consent", "approved", "approval", "grant", "granted", "allow", "authority_given", "agent", "agent_id", "bot", "token", "secret", "password"];

/// Why a request was refused. The words of the boundary: the tokens and the codes never change.
pub(super) mod refusal {
    use super::Why;

    pub(crate) const NOT_AN_OBJECT: Why = Why::no("bad_request", "not_an_object", "a request is a JSON object");
    pub(crate) const NOT_V1: Why = Why::no("bad_request", "not_v1", "this door speaks version 1");
    pub(crate) const UNKNOWN_KEY: Why = Why::no("bad_request", "unknown_key", "a key that is not one of the boundary's");
    pub(crate) const CLAIM: Why = Why::no("bad_request", "claim_not_taken", "a grant, a name or a claim of who is asking is not taken from a request");
    pub(crate) const NOT_A_REQUEST_DOOR: Why = Why::no("bad_request", "takes_words", "this door takes words and gives requests: it does not take one");
    pub(crate) const NO_HOST: Why = Why::no("bad_request", "no_host", "the host's facts are needed");
    pub(crate) const BAD_HOST: Why = Why::no("bad_request", "bad_host", "the host's facts are a Thread, a caller, a clock and what it holds");
    pub(crate) const BAD_ID: Why = Why::no("bad_request", "bad_id", "an opaque word is 1 to 128 characters of one line");
    pub(crate) const BAD_NUMBER: Why = Why::no("bad_request", "bad_number", "a number is whole and not negative");
    pub(crate) const BAD_LEASE: Why = Why::no("bad_request", "bad_lease", "a lease is as the boundary tells it");
    pub(crate) const BAD_PENDING: Why = Why::no("bad_request", "bad_pending", "a step that waits for a yes is an element by what it is, and the kind of its action");
    pub(crate) const BAD_SEEN: Why = Why::no("bad_request", "bad_seen", "a look is a frame and a tree");
    pub(crate) const BAD_UTTERANCE: Why = Why::no("bad_request", "bad_utterance", "words are a kind and a text of a bounded length");
    pub(crate) const NEEDS_PERSON: Why = Why::no("needs_person", "needs_person", "only the person's own words are heard here: an agent's or a bot's are not");
}

/// The one door: a request in, an answer out. An answer always has `v`, `ok` (a bool), `reason`, `route` and `why`, and a `code` when it is not `ok`.
pub(super) fn handle(request: &Value) -> Value {
    match read(request) {
        Ok((ctx, said)) => answer(&decide::decide(&ctx, &said)),
        Err(why) => answer(&Decision::Refuse(why)),
    }
}

/// A request, read whole or refused: no part of one that is wrong is used.
pub(super) fn read(request: &Value) -> Result<(Context, Said), Why> {
    let Some(top) = request.as_object() else { return Err(refusal::NOT_AN_OBJECT) };
    keys(top, TOP_KEYS, true)?;
    if top.get("v").and_then(Value::as_u64) != Some(VERSION) {
        return Err(refusal::NOT_V1);
    }
    let host = top.get("host").ok_or(refusal::NO_HOST)?.as_object().ok_or(refusal::BAD_HOST)?;
    keys(host, HOST_KEYS, false)?;
    let thread = opaque(host, "thread")?.ok_or(refusal::BAD_HOST)?;
    if host.get("caller").and_then(Value::as_str) != Some("person") {
        return Err(refusal::NEEDS_PERSON);
    }
    let now_ms = number(host, "now_ms")?.ok_or(refusal::BAD_HOST)?;
    let lease = match host.get("lease") {
        None | Some(Value::Null) => None,
        Some(lease) => lease_of(lease, thread)?,
    };
    let voice = match host.get("voice") {
        None | Some(Value::Null) => Voice::default(),
        Some(voice) => voice_of(voice)?,
    };
    let seen = match host.get("seen") {
        None | Some(Value::Null) => None,
        Some(seen) => Some(seen_of(seen)?),
    };
    let said = said_of(top.get("utterance").ok_or(refusal::BAD_UTTERANCE)?)?;
    let Voice { capture, latest, working, can_replay, pending } = voice;
    Ok((Context { thread: thread.to_string(), now_ms, lease, capture, latest, seen, working, can_replay, pending }, said))
}

/// The keys of an object, each of them allowed: a claim is refused as a claim, a key of a request of the boundary (at the top) as one, and any other as unknown.
fn keys(map: &Map<String, Value>, allowed: &[&str], at_the_top: bool) -> Result<(), Why> {
    for key in map.keys().map(String::as_str) {
        if CLAIM_KEYS.contains(&key) {
            return Err(refusal::CLAIM);
        }
        if allowed.contains(&key) {
            continue;
        }
        return Err(if at_the_top && REQUEST_KEYS.contains(&key) { refusal::NOT_A_REQUEST_DOOR } else { refusal::UNKNOWN_KEY });
    }
    Ok(())
}

/// A key that holds an opaque word as the boundary has it, one line of 1 to 128 characters, or none.
fn opaque<'a>(map: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, Why> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if !text.is_empty() && text.chars().count() <= MOST_ID && !text.chars().any(char::is_control) => Ok(Some(text.as_str())),
        Some(_) => Err(refusal::BAD_ID),
    }
}

/// A key that holds a whole number that is not negative, or none.
fn number(map: &Map<String, Value>, key: &str) -> Result<Option<u64>, Why> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(number) => number.as_u64().map(Some).ok_or(refusal::BAD_NUMBER),
    }
}

/// The lease the host says the controller holds, as the boundary tells it. A lease of another Thread, or one whose time is out, is none: nothing is lent to this one.
fn lease_of(value: &Value, thread: &str) -> Result<Option<Lease>, Why> {
    let map = value.as_object().ok_or(refusal::BAD_LEASE)?;
    keys(map, LEASE_KEYS, false)?;
    let id = opaque(map, "id")?.ok_or(refusal::BAD_LEASE)?;
    let owner = opaque(map, "thread")?.ok_or(refusal::BAD_LEASE)?;
    let window = opaque(map, "window")?.ok_or(refusal::BAD_LEASE)?;
    let generation = opaque(map, "generation")?.ok_or(refusal::BAD_LEASE)?;
    let frame = opaque(map, "frame")?.map(str::to_string);
    let scope = map.get("scope").and_then(Value::as_str).and_then(Scope::parse).ok_or(refusal::BAD_LEASE)?;
    let authority = map.get("authority").and_then(Value::as_str).and_then(Authority::parse).ok_or(refusal::BAD_LEASE)?;
    let paused = map.get("paused").and_then(Value::as_bool).ok_or(refusal::BAD_LEASE)?;
    let left_ms = number(map, "left_ms")?.ok_or(refusal::BAD_LEASE)?;
    if owner != thread || left_ms == 0 {
        return Ok(None);
    }
    Ok(Some(Lease { id: id.to_string(), window: window.to_string(), generation: generation.to_string(), frame, scope, authority, paused }))
}

/// What the host says of the voice's side of the Thread.
#[derive(Default)]
struct Voice {
    capture: String,
    latest: u32,
    working: Option<bool>,
    can_replay: Option<bool>,
    pending: Option<Pending>,
}

/// The microphone's facts: the opening that is listened to now, the place of the newest partial it has had, whether the agent is working the window right now, whether the
/// Thread has kept steps to repeat, and the step that waits for a yes, if one does.
fn voice_of(value: &Value) -> Result<Voice, Why> {
    let map = value.as_object().ok_or(refusal::BAD_HOST)?;
    keys(map, VOICE_KEYS, false)?;
    let capture = opaque(map, "capture")?.unwrap_or_default().to_string();
    let latest = number(map, "latest")?.map_or(Ok(0), u32::try_from).map_err(|_| refusal::BAD_NUMBER)?;
    let pending = match map.get("pending") {
        None | Some(Value::Null) => None,
        Some(pending) => Some(pending_of(pending)?),
    };
    Ok(Voice { capture, latest, working: known(map, "working")?, can_replay: known(map, "can_replay")?, pending })
}

/// A key that holds a bool, or none, which is not known.
fn known(map: &Map<String, Value>, key: &str) -> Result<Option<bool>, Why> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(flag)) => Ok(Some(*flag)),
        Some(_) => Err(refusal::BAD_HOST),
    }
}

/// The step that waits for the person's yes: an element named by what it is (the agent's words, so only ever the keys of a selector, and bounded), the kind of its action, and
/// whether the person has been shown it.
fn pending_of(value: &Value) -> Result<Pending, Why> {
    let map = value.as_object().ok_or(refusal::BAD_PENDING)?;
    keys(map, PENDING_KEYS, false)?;
    let selector = map.get("selector").filter(|selector| selector_is_fit(selector)).ok_or(refusal::BAD_PENDING)?;
    let kind = match map.get("action") {
        Some(Value::String(word)) => Some(word.as_str()),
        Some(Value::Object(action)) => action.get("kind").and_then(Value::as_str),
        _ => None,
    };
    let kind = ACTION_KINDS.iter().copied().find(|known| Some(*known) == kind).ok_or(refusal::BAD_PENDING)?;
    Ok(Pending { selector: selector.clone(), kind, previewed: known(map, "previewed")?.unwrap_or(false) })
}

/// A selector that names an element by what it is, and is not too big to be sent on.
fn selector_is_fit(selector: &Value) -> bool {
    let Some(map) = selector.as_object() else { return false };
    !map.is_empty() && map.keys().all(|key| SELECTOR_KEYS.contains(&key.as_str())) && selector.to_string().len() <= MOST_SELECTOR
}

/// The last look at the window: the frame and the tree it showed.
fn seen_of(value: &Value) -> Result<Seen, Why> {
    let map = value.as_object().ok_or(refusal::BAD_SEEN)?;
    keys(map, SEEN_KEYS, false)?;
    let frame = opaque(map, "frame")?.ok_or(refusal::BAD_SEEN)?;
    let tree = map.get("tree").filter(|tree| tree.is_object()).ok_or(refusal::BAD_SEEN)?;
    Ok(Seen { frame: frame.to_string(), tree: tree.clone() })
}

/// The words, as the host passed them on. Whatever else the object says is refused.
fn said_of(utterance: &Value) -> Result<Said, Why> {
    let map = utterance.as_object().ok_or(refusal::BAD_UTTERANCE)?;
    for key in map.keys().map(String::as_str) {
        if CLAIM_KEYS.contains(&key) {
            return Err(refusal::CLAIM);
        }
        if !SAID_KEYS.contains(&key) {
            return Err(refusal::BAD_UTTERANCE);
        }
    }
    let kind = map.get("kind").and_then(Value::as_str).and_then(Kind::parse).ok_or(refusal::BAD_UTTERANCE)?;
    let source = match map.get("source") {
        None => Source::Voice,
        Some(word) => word.as_str().and_then(Source::parse).ok_or(refusal::BAD_UTTERANCE)?,
    };
    let text = map.get("text").and_then(Value::as_str).filter(|text| text.len() <= MOST_TEXT).ok_or(refusal::BAD_UTTERANCE)?;
    // Typed words are whole when they are sent, and have no microphone to be old against.
    if source == Source::Typed && (kind == Kind::Partial || map.contains_key("capture") || map.contains_key("seq")) {
        return Err(refusal::BAD_UTTERANCE);
    }
    let bad = |_: Why| refusal::BAD_UTTERANCE;
    Ok(Said {
        kind,
        source,
        text: text.to_string(),
        capture: opaque(map, "capture").map_err(bad)?.unwrap_or_default().to_string(),
        seq: number(map, "seq").map_err(bad)?.map_or(Ok(0), u32::try_from).map_err(|_| refusal::BAD_UTTERANCE)?,
        at_ms: number(map, "at_ms").map_err(bad)?,
    })
}

/// The answer to words: what the adapter decided, and the request that goes with it when there is one.
pub(super) fn answer(decision: &Decision) -> Value {
    let (why, route, ok, consume) = match decision {
        Decision::Pass(why) => (why, "pass", true, false),
        Decision::Ignore(why) => (why, "ignore", true, false),
        Decision::Refuse(why) => (why, "refuse", false, false),
        // What is asked is, as a rule, the words and nothing besides: they are not also a message to the agent. Words that tell the agent to work are both.
        Decision::Ask(ask) => (&ask.why, "ask", true, ask.consume),
    };
    let mut out = Map::new();
    out.insert("v".into(), json!(VERSION));
    out.insert("ok".into(), json!(ok));
    out.insert("reason".into(), json!(why.words));
    if !ok {
        out.insert("code".into(), json!(why.code.unwrap_or("failed")));
    }
    out.insert("route".into(), json!(route));
    out.insert("why".into(), json!(why.token));
    out.insert("consume".into(), json!(consume));
    if let Decision::Ask(ask) = decision {
        if let Some(request) = &ask.request {
            out.insert("request".into(), request.clone());
        }
        if let Some(next) = ask.next {
            out.insert("next".into(), json!(next));
            out.insert("within_ms".into(), json!(decide::ASK_AGAIN_WITHIN_MS));
        }
        if let Some(need) = &ask.authority {
            out.insert("authority".into(), json!({"needed": true, "scope": need.scope.word(), "level": need.level.word(), "given": "on_screen"}));
        }
        if let Some(kind) = ask.approval {
            out.insert("approval".into(), json!({"needed": true, "kind": kind, "given": "on_screen"}));
        }
        if let Some(evidence) = &ask.evidence {
            out.insert("evidence".into(), evidence.clone());
        }
    }
    Value::Object(out)
}

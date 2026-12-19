//! The Mac's adapter, spoken to as the controller's backend.
//!
//! The controller asks its backend in the words of version 1 and hands it the host's context beside the request (`Request::unforwarded`). The Mac's adapter reads
//! the same boundary a little differently: an element is its number or a role and a `label`, the one action is `press`, the answer carries the window's facts
//! under `evidence` and the tree as the lines of the outline. `Mac` is the controller's backend over a call to the Mac (`native`): it takes the context off, puts the
//! request into what the Mac reads, and puts the answer into what the controller reads.
//!
//! The Thread, the lease, the window and its generation are the host's: they are taken from the lease the controller holds, never from what the agent said.
//! What the Mac cannot do is refused here and never guessed at: it presses, so a `type`, a `key`, a `scroll` or a `focus` is `failed`; it does not look at what is
//! around an element, so a selector with `within` is `failed`; it keeps its own pictures in a folder of its own, and a path is not a picture that the controller can
//! give on, so they are not carried: the tree is the way to look. So a picture that an agent asks for (`image`) is `failed` here, and so is a look at a screen,
//! which is nothing but a picture: the Mac is not asked, so that nothing is captured for an answer that cannot be given, and a yes is never an empty one.
//! A place on the screen is the one thing of that kind that is carried, and only one: where the Mac drew its mark for a point (`Op::Show`), in the points of the
//! screens taken as one, for the host to ring the same element on the strip. A look names no place and a press names none: the controller never works an element
//! by where it is.
//!
//! One order differs. The controller looks at a window before it lends it (the first look of a grant has no lease yet), and the Mac looks only once a lease is armed,
//! which needs the id of the lease that the controller makes when it lends. The window the person picked and the host bound (`Picked`) answers that first look,
//! and nothing else: it is what the person chose, said back, and the Mac is not asked.

use super::outline;
use crate::screen::attended::{Action, Adapter, Caller, Code, Host, Op, Refusal, Request, Response, Scope, Selector, VERSION};
use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};
use std::sync::Mutex;

/// The window the person picked, as the host bound it for the Mac.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
    pub window: String,
    pub generation: String,
    pub app: String,
    pub title: String,
}

/// The controller's backend over the Mac's adapter.
pub struct Mac {
    native: Box<dyn Fn(&Value) -> Value + Send + Sync>,
    picked: Mutex<Option<Picked>>,
}

impl Mac {
    /// `native` is one call of the Mac's adapter, the request in its words and its reply.
    pub fn new(native: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Mac {
        Mac { native: Box::new(native), picked: Mutex::new(None) }
    }

    /// The host says which window the person picked, before the lease for it is asked for.
    pub fn pick(&self, picked: Picked) {
        *self.picked.locked() = Some(picked);
    }

    /// The host lets go of the pick: the lease is over, or was never made.
    pub fn forget(&self) {
        *self.picked.locked() = None;
    }

    /// The first look of a grant: the controller asks for the window it is about to lend before there is a lease, and it is the pick that says what the window is.
    fn first_look(&self, request: &Request, host: &Host) -> Option<Value> {
        if request.op != Op::Preview || host.lease.is_some() || host.caller != Caller::Person {
            return None;
        }
        let picked = self.picked.locked().clone();
        Some(match picked {
            Some(picked) if request.window.as_deref() == Some(picked.window.as_str()) => {
                let mut response = Response::yes("the window the person picked");
                response.evidence = Some(json!({ "window": { "app": picked.app, "title": picked.title } }));
                response.window = Some(picked.window);
                response.generation = Some(picked.generation);
                response.to_value()
            }
            _ => no(Code::WrongWindow, "that is not the window that was picked"),
        })
    }
}

impl Adapter for Mac {
    fn handle(&self, call: &Value) -> Value {
        let (request, host) = match Request::unforwarded(call) {
            Ok(pair) => pair,
            Err(refusal) => return Response::from(refusal).to_value(),
        };
        if let Some(known) = self.first_look(&request, &host) {
            return known;
        }
        match asked(&request, &host) {
            Ok(mac) => told(request.op, &(self.native)(&mac)),
            Err(refusal) => Response::from(refusal).to_value(),
        }
    }
}

// ---- the request: the controller's words into the Mac's ---------------------------------------------------------

fn asked(request: &Request, host: &Host) -> Result<Value, Refusal> {
    if request.op == Op::Replay {
        return Err(Refusal::new(Code::Failed, "the Mac is asked one step at a time: a replay is a look and then an act for each step"));
    }
    // What the Mac makes of a window or a screen is a file in its own folder, and nothing here carries a file or pixels to an agent. A picture that was asked for,
    // and a look at a screen (which has no tree, only its picture), are refused before the Mac is asked: asking would capture the screen for an answer that cannot
    // be given.
    if request.image {
        return Err(Refusal::new(Code::Failed, "the Mac gives no picture of a window to an agent yet: the tree says what the window shows"));
    }
    if request.op == Op::Preview && request.scope == Scope::Display {
        return Err(Refusal::new(Code::Failed, "a screen is looked at by its picture, which the Mac does not give to an agent yet: nothing was captured"));
    }
    let mut out = Map::new();
    out.insert("v".to_string(), json!(VERSION));
    out.insert("op".to_string(), json!(request.op.word()));
    out.insert("thread".to_string(), json!(host.thread));
    // What was approved is the lease's, which the controller holds; what the request said of it was compared with it before the Mac was asked.
    let (lease, window, generation) = match &host.lease {
        Some(facts) => (Some(&facts.id), Some(&facts.window), Some(&facts.generation)),
        None => (request.lease.as_ref(), request.window.as_ref(), request.generation.as_ref()),
    };
    for (key, value) in [("lease", lease), ("window", window), ("generation", generation), ("frame", request.frame.as_ref())] {
        if let Some(text) = value {
            out.insert(key.to_string(), json!(text));
        }
    }
    out.insert("scope".to_string(), json!(request.scope.word()));
    if let Some(selector) = &request.selector {
        out.insert("selector".to_string(), selector_of(selector)?);
    }
    if let Some(action) = &request.action {
        out.insert("action".to_string(), json!(action_of(action)?));
    }
    Ok(Value::Object(out))
}

fn selector_of(selector: &Selector) -> Result<Value, Refusal> {
    if let Some(reference) = &selector.reference {
        let number = reference.parse::<u64>().map_err(|_| Refusal::new(Code::NotFound, "that is not a number of an element of the Mac's tree"))?;
        return Ok(json!({ "ref": number }));
    }
    if !selector.within.is_empty() {
        return Err(Refusal::new(Code::Failed, "the Mac does not look at what is around an element: name it by its number, or by its role and its name"));
    }
    let (Some(role), Some(name)) = (&selector.role, &selector.name) else {
        return Err(Refusal::new(Code::Failed, "the Mac names an element by its number, or by its role and its name together"));
    };
    let mut out = Map::new();
    out.insert("role".to_string(), json!(role));
    out.insert("label".to_string(), json!(name));
    if let Some(nth) = selector.nth {
        out.insert("nth".to_string(), json!(nth));
    }
    Ok(Value::Object(out))
}

fn action_of(action: &Action) -> Result<&'static str, Refusal> {
    match action {
        Action::Click => Ok("press"),
        other => Err(Refusal::new(Code::Failed, format!("the Mac presses an element; it does not `{}` yet", other.kind()))),
    }
}

// ---- the answer: the Mac's words into the controller's ----------------------------------------------------------

fn told(op: Op, reply: &Value) -> Value {
    let Value::Object(map) = reply else { return no(Code::Failed, "the Mac's reply is not an object") };
    let Some(ok) = map.get("ok").and_then(Value::as_bool) else { return no(Code::Failed, "the Mac's reply has no ok") };
    let evidence = map.get("evidence").and_then(Value::as_object);
    let said = |key: &str| evidence.and_then(|facts| facts.get(key)).and_then(Value::as_str);
    let reason = map.get("reason").and_then(Value::as_str).filter(|reason| !reason.is_empty());
    if !ok {
        return no(code_of(said("code").unwrap_or("platform")), reason.unwrap_or("the Mac did not do it"));
    }
    let mut response = Response::yes(reason.unwrap_or_else(|| done_words(op)));
    response.window = said("window").map(str::to_string);
    response.generation = said("generation").map(str::to_string);
    response.frame = said("frame").map(str::to_string);
    if let Some(outline) = map.get("tree").and_then(Value::as_str) {
        response.tree = outline::parse(outline, said("title").unwrap_or_default());
    }
    response.evidence = Some(Value::Object(facts_of(evidence)));
    response.to_value()
}

/// What the controller reads of what the Mac saw or did: the window's app and title, the element, and where the lease stands. The path of a picture is not given on, nor is
/// the place of an element that was looked at or worked; the place of the mark that the Mac drew for a point is, with the element it was drawn for (`target_of`).
fn facts_of(evidence: Option<&Map<String, Value>>) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(evidence) = evidence else { return out };
    let text = |key: &str| evidence.get(key).and_then(Value::as_str).map(str::to_string);
    if let Some(app) = text("app") {
        out.insert("window".to_string(), json!({ "app": app, "title": text("title").unwrap_or_default() }));
    }
    let element = evidence.get("element").or_else(|| evidence.get("acted").and_then(|acted| acted.get("element")));
    if let Some(element) = element.and_then(Value::as_object) {
        out.insert("target".to_string(), target_of(element, false));
    } else if let Some(mark) = evidence.get("highlight").and_then(Value::as_object) {
        // A point is answered with the element that was marked and where.
        out.insert("target".to_string(), target_of(mark, true));
    }
    if let Some(state) = text("state") {
        out.insert("state".to_string(), json!(state));
    }
    if evidence.contains_key("highlight") {
        out.insert("pointed".to_string(), json!(true));
    }
    out
}

/// The element as the controller reads it. `marked` is for the element of a mark that the Mac drew, which is the one that has a place: the Mac's `screen` (the left, the top, the
/// width and the height, in points of the screens taken as one) becomes `rect`, when it can be believed (`place_of`). What an element is is read the same in every answer.
fn target_of(element: &Map<String, Value>, marked: bool) -> Value {
    let mut out = Map::new();
    if let Some(number) = element.get("ref").and_then(Value::as_u64) {
        out.insert("ref".to_string(), json!(number.to_string()));
    }
    if let Some(role) = element.get("role").and_then(Value::as_str) {
        out.insert("role".to_string(), json!(role));
    }
    if let Some(label) = element.get("label").and_then(Value::as_str) {
        out.insert("name".to_string(), json!(label));
    }
    if let Some(enabled) = element.get("enabled").and_then(Value::as_bool) {
        out.insert("enabled".to_string(), json!(enabled));
    }
    // Only what the Mac says is said: an element whose kind the Mac did not tell is not told to be an ordinary one, and the controller reads it as a secret.
    if let Some(secure) = element.get("secure").and_then(Value::as_bool) {
        out.insert("secure".to_string(), json!(secure));
    }
    if marked && let Some(place) = place_of(element) {
        out.insert("rect".to_string(), place);
    }
    Value::Object(out)
}

/// The farthest from the origin that a place, or a size, may be in points: far beyond the screens of any desk, so that only a number that is not a place at all is out of it.
const FARTHEST_POINT: f64 = 100_000.0;

/// Where the Mac drew a mark, as a place the host may ring: four numbers that are finite and within a desk, with a size. A field that holds a secret has none, and neither has an
/// element of which the Mac did not say that it holds none: a ring over a place where a secret is typed tells where it is, and nothing is lost by not drawing one.
fn place_of(element: &Map<String, Value>) -> Option<Value> {
    if element.get("secure").and_then(Value::as_bool) != Some(false) {
        return None;
    }
    let numbers: Vec<f64> = element.get("screen")?.as_array()?.iter().map(Value::as_f64).collect::<Option<_>>()?;
    let [x, y, w, h] = numbers[..] else { return None };
    let within = |number: f64| number.is_finite() && number.abs() <= FARTHEST_POINT;
    (within(x) && within(y) && within(w) && within(h) && w > 0.0 && h > 0.0).then(|| json!({ "x": x, "y": y, "w": w, "h": h }))
}

fn no(code: Code, reason: &str) -> Value {
    Response::no(code, reason).to_value()
}

fn done_words(op: Op) -> &'static str {
    match op {
        Op::Preview => "looked",
        Op::Show => "pointed",
        Op::Act => "pressed",
        Op::Pause => "paused",
        Op::Stop => "stopped",
        Op::Resume => "went on",
        Op::Replay => "done",
    }
}

/// The controller's word for a code of the Mac's adapter: what it has no word for is `failed`, and the Mac's own words, which are the reason, say the rest.
fn code_of(word: &str) -> Code {
    match word {
        "bad_request" | "version" | "unknown_key" => Code::BadRequest,
        "not_armed" => Code::NoLease,
        "busy" => Code::Busy,
        "context_mismatch" => Code::WrongLease,
        "view_only" | "scope" => Code::ViewOnly,
        "expired" => Code::Expired,
        "paused" | "interrupted" => Code::Paused,
        "revoked" => Code::Revoked,
        "window_gone" => Code::WindowGone,
        "window_ambiguous" | "ambiguous" => Code::Ambiguous,
        "own_window" => Code::OwnWindow,
        "stale_frame" | "needs_lookup" | "display_changed" | "tree_mismatch" => Code::Stale,
        "no_element" => Code::NotFound,
        "secret_field" | "secret_in_view" => Code::Protected,
        _ => Code::Failed,
    }
}

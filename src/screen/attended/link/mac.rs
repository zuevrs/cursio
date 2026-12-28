//! The Mac's adapter, spoken to as the controller's backend.
//!
//! The controller asks its backend in the words of version 1 and hands it the host's context beside the request (`Request::unforwarded`). The Mac's adapter reads
//! the same boundary a little differently: an element is its number or a role and a `label`, a click is `press` and an edit carries its text, the answer carries the window's facts
//! under `evidence` and the tree as the lines of the outline. `Mac` is the controller's backend over a call to the Mac (`native`): it takes the context off, puts the
//! request into what the Mac reads, and puts the answer into what the controller reads.
//!
//! The Thread, the lease, the window and its generation are the host's: they are taken from the lease the controller holds, never from what the agent said.
//! What the Mac cannot do is refused here and never guessed at: a `key` or a `focus` is `failed`; it does not look at what is
//! around an element, so a selector with `within` is `failed`; a file that the Mac keeps in a folder of its own is not a picture that the controller can give on, and
//! it is never carried: the tree is the way to look, and a picture is the one thing besides it that goes on, and only as bytes (below).
//! A place on the screen is the one thing of that kind that is carried, and only one: where the Mac drew its mark for a point (`Op::Show`), in the points of the
//! screens taken as one, for the host to ring the same element on the strip. A look names no place and a press names none: the controller never works an element
//! by where it is.
//!
//! A picture of a window or of a screen is the one picture that goes on, and only as the Mac gives it: bytes, with a size, of the window or the screen that the lease is
//! of, of the generation it was lent in and the frame that the agent was given, within the size and the weight that the agent named, and with the Mac's word that nothing
//! protected was in view (`evidence.masked`); of a screen also with its word that the person said yes to showing it to this agent (`evidence.agreed`). Which agent it is for,
//! the Mac's link is told by the host (`Mac::seat`, with the Thread) and by no one else, and none is asked for while the host has said none, since asking would capture the
//! window or the screen for an answer that cannot be given. A picture that comes without a word, of another window or screen, generation or frame, as a path or a file, or
//! over the bound is a refusal and not a look without it. One of another window or screen than the lent one ends the lease (`window_gone`), and so does a screen that is
//! gone or is set up otherwise: the person's yes was to it as it was, and the host is told. A Mac whose window source gives no picture as bytes yet does not understand
//! the ask and says so before it captures anything. A screen is looked at and nothing else: a point, a press, a replay, an element or an action for it is `view_only`
//! here, and the Mac is not asked. Its look names the screen and nothing of where it is.
//!
//! One order differs. The controller looks at a window before it lends it (the first look of a grant has no lease yet), and the Mac looks only once a lease is armed,
//! which needs the id of the lease that the controller makes when it lends. The window the person picked and the host bound (`Picked`) answers that first look,
//! and nothing else: it is what the person chose, said back, and the Mac is not asked.

use super::outline;
use crate::screen::attended::budget::weight_of;
use crate::screen::attended::{Action, Adapter, Caller, Code, Host, ImageBound, MOST_IMAGE_BYTES, Op, Refusal, Request, Response, Scope, Selector, VERSION};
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

/// The agent that the host seated at a Thread: a Thread's own, and none else's.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seat {
    thread: String,
    agent: String,
}

/// The controller's backend over the Mac's adapter.
pub struct Mac {
    native: Box<dyn Fn(&Value) -> Value + Send + Sync>,
    picked: Mutex<Option<Picked>>,
    /// The agent that is at the Thread of the lease, as the host said it: the one a picture of a window or of a screen, and a look at a screen, are asked for.
    seat: Mutex<Option<Seat>>,
}

impl Mac {
    /// `native` is one call of the Mac's adapter, the request in its words and its reply.
    pub fn new(native: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Mac {
        Mac { native: Box::new(native), picked: Mutex::new(None), seat: Mutex::new(None) }
    }

    /// The host says which window the person picked, before the lease for it is asked for.
    pub fn pick(&self, picked: Picked) {
        *self.picked.locked() = Some(picked);
    }

    /// The host says which agent is at the Thread that a window or a screen is lent to, with the pick. A picture is asked of the Mac for this agent, at this Thread, and
    /// for none else, and none is asked for while the host has said none; a look at a screen names the agent too, for the Mac to compare with the one that the person said
    /// yes to.
    pub fn seat(&self, thread: &str, agent: &str) {
        *self.seat.locked() = Some(Seat { thread: thread.to_string(), agent: agent.to_string() });
    }

    /// The host lets go of the pick and of the agent: the lease is over, or was never made.
    pub fn forget(&self) {
        *self.picked.locked() = None;
        *self.seat.locked() = None;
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
        if matches!(request.action, Some(Action::Key(_))) && call["host"]["approval"].as_str().is_none_or(str::is_empty) {
            return no(Code::Denied, "review the key first");
        }
        if let Some(known) = self.first_look(&request, &host) {
            return known;
        }
        let seat = self.seat.locked().clone();
        match asked(&request, &host, seat.as_ref()) {
            Ok(mac) => told(&request, &host, &(self.native)(&mac)),
            Err(refusal) => Response::from(refusal).to_value(),
        }
    }
}

// ---- the request: the controller's words into the Mac's ---------------------------------------------------------

fn asked(request: &Request, host: &Host, seat: Option<&Seat>) -> Result<Value, Refusal> {
    // A screen is looked at and nothing else is done to it: no point, no press, no replay, and no element or action in a look, whatever else was said.
    if request.scope == Scope::Display
        && (matches!(request.op, Op::Show | Op::Act | Op::Replay) || request.selector.is_some() || request.action.is_some())
    {
        return Err(Refusal::new(Code::ViewOnly, "a screen is looked at, and nothing is pointed at, pressed or typed on it"));
    }
    if request.op == Op::Replay {
        return Err(Refusal::new(Code::Failed, "the Mac is asked one step at a time: a replay is a look and then an act for each step"));
    }
    // The agent that the host seated at this Thread, and no other: what an agent said of it is not carried.
    let recipient = seat.filter(|seat| seat.thread == host.thread).map(|seat| seat.agent.as_str());
    // A picture, of a window or of a screen, is asked of the Mac only when it may be given (`picture_may_be_asked`): asking would capture it for an answer that cannot
    // be given.
    if request.image {
        picture_may_be_asked(request, host, recipient)?;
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
    // A look at a screen is for an agent, which only the host knows: it is the one that the host seated, and what an agent said of it is not carried.
    if let (Scope::Display, Op::Preview, Some(recipient)) = (request.scope, request.op, recipient) {
        out.insert("recipient".to_string(), json!(recipient));
    }
    if request.image {
        // The size and the weight that the agent can take go with it, always as a bound and so always as bytes; the Mac cuts to them, and what it gives that is over
        // them is not given on.
        let bound = bound_of(request);
        out.insert("image".to_string(), json!({ "max_side": bound.side, "max_bytes": bound.bytes }));
    }
    if let Some(selector) = &request.selector {
        out.insert("selector".to_string(), selector_of(selector)?);
    }
    if let Some(action) = &request.action {
        if matches!(action, Action::Type(_) | Action::Key(_) | Action::Scroll(-1 | 1)) {
            if matches!(action, Action::Scroll(_)) && host.caller == Caller::Agent && recipient.is_none() {
                return Err(Refusal::new(Code::Denied, "scroll needs the current agent"));
            }
            if request.op != Op::Act { return Err(Refusal::new(Code::Failed, "a control change needs an act")) }
            let Some(lease) = &host.lease else { return Err(Refusal::new(Code::NoLease, "look again")) };
            if host.caller == Caller::Bot || lease.scope != Scope::Window || lease.authority != super::super::Authority::Do
                || lease.paused || lease.left_ms == 0 || host.thread != lease.thread || request.frame.is_none()
                || request.frame != lease.frame || request.lease.as_ref() != Some(&lease.id)
                || request.window.as_ref() != Some(&lease.window) || request.generation.as_ref() != Some(&lease.generation)
            {
                return Err(Refusal::new(Code::Stale, "look again before acting"));
            }
            let target = host.target.as_ref().ok_or_else(|| Refusal::new(Code::Failed, "look up the control first"))?;
            let id = target["ref"].as_str().and_then(outline::handle)
                .ok_or_else(|| Refusal::new(Code::Stale, "look up the control again"))?;
            let Some(selection) = out.get("selector") else { return Err(Refusal::new(Code::NotFound, "look up the control first")) };
            let same = match selection.get("ref") {
                Some(number) => number.as_u64() == Some(id as u64),
                None => selection["role"] == target["role"] && selection["label"] == target["name"],
            };
            if !same || target["secure"] != false || target["enabled"] != true
            {
                return Err(Refusal::new(Code::Denied, "the selected control is unavailable"));
            }
            let work = match action {
                Action::Key(keys) if keys.len() == 1 && crate::screen::attended_guard::canonical_key(&keys[0])
                    && matches!(target["role"].as_str(), Some("AXTextField" | "AXTextArea")) =>
                    json!({"kind":"key","key":keys[0]}),
                Action::Type(text) if matches!(target["role"].as_str(), Some("AXTextField" | "AXTextArea")) =>
                    json!({ "kind": "type", "text": text }),
                Action::Scroll(lines) if target["role"] == "AXScrollArea" =>
                    json!({ "kind": "scroll", "lines": lines }),
                _ => return Err(Refusal::new(Code::Denied, "the selected control does not support this action")),
            };
            out.insert("selector".into(), json!({ "ref": id }));
            out.insert("action".into(), work);
        } else {
            out.insert("action".to_string(), json!(action_of(action)?));
        }
    }
    Ok(Value::Object(out))
}

/// What a lease is of, in the words of a refusal.
fn what_is(scope: Scope) -> &'static str {
    if scope == Scope::Display { "screen" } else { "window" }
}

/// The side and the weight of a picture that the agent did not bound: a small one, as a screen is pictured by the Mac when it is not told (a picture is an exception,
/// and an agent that needs more can ask for it).
const UNNAMED_SIDE: u32 = 768;
const UNNAMED_BYTES: u64 = 256 << 10;

/// What a picture of this ask may be at most: what the agent named, or a small one.
fn bound_of(request: &Request) -> ImageBound {
    request.image_bound.unwrap_or(ImageBound { side: UNNAMED_SIDE, bytes: UNNAMED_BYTES })
}

/// Whether a picture may be asked of the Mac at all: for the agent that the host seated at this Thread, in the lease that the controller holds (of the same kind of
/// thing as the ask, not held back), and of the frame that the lease was last given. Without these the Mac is not asked. (A request has a picture only in a look, and
/// only of a frame: that is how it is read.)
fn picture_may_be_asked(request: &Request, host: &Host, recipient: Option<&str>) -> Result<(), Refusal> {
    let what = what_is(request.scope);
    if recipient.is_none() {
        return Err(Refusal::new(Code::Failed, format!("no picture of this {what} is given: the host has not said which agent it is for, so nothing was captured")));
    }
    let Some(lease) = &host.lease else {
        return Err(Refusal::new(Code::NoLease, format!("a picture is of a {what} that is lent: there is no lease")));
    };
    if lease.scope != request.scope {
        return Err(Refusal::new(Code::WrongWindow, format!("the lease is for a {}", what_is(lease.scope))));
    }
    if lease.thread != host.thread {
        return Err(Refusal::new(Code::WrongThread, format!("that is not the lease of this Thread: no picture of the {what} is given")));
    }
    if lease.paused {
        return Err(Refusal::new(Code::Paused, "the lease is held back: no picture is made"));
    }
    // The frame of a picture is the one that the lease was last given, and one that none was given is no frame of it.
    match (&request.frame, &lease.frame) {
        (Some(asked), Some(last)) if asked == last => Ok(()),
        _ => Err(Refusal::new(Code::Stale, format!("a picture is of the {what} as it was seen last: look first"))),
    }
}

fn selector_of(selector: &Selector) -> Result<Value, Refusal> {
    if let Some(reference) = &selector.reference {
        let number = outline::handle(reference).ok_or_else(|| Refusal::new(Code::NotFound, "that is not a number of an element of the Mac's tree"))?;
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

fn told(request: &Request, host: &Host, reply: &Value) -> Value {
    let Value::Object(map) = reply else { return no(Code::Failed, "the Mac's reply is not an object") };
    let Some(ok) = map.get("ok").and_then(Value::as_bool) else { return no(Code::Failed, "the Mac's reply has no ok") };
    let evidence = map.get("evidence").and_then(Value::as_object);
    let said = |key: &str| evidence.and_then(|facts| facts.get(key)).and_then(Value::as_str);
    let reason = map.get("reason").and_then(Value::as_str).filter(|reason| !reason.is_empty());
    if !ok {
        let word = said("code").unwrap_or("platform");
        // A Mac whose window source gives no picture as bytes yet does not understand the ask for one, and says so before it captures anything: that is told as what it is.
        if request.image && request.scope == Scope::Window && matches!(word, "bad_request" | "unknown_key") {
            return no(Code::Failed, "the Mac gives no picture of a window as bytes yet: the tree says what the window shows");
        }
        if word == "unconfirmed" && matches!(&request.action, Some(Action::Type(_) | Action::Key(_) | Action::Scroll(_))) {
            let mut stopped = Response::no(Code::Failed, "The field may have changed. Check the window before continuing.");
            stopped.evidence = Some(json!({"sent":true,"verified":false}));
            return stopped.to_value();
        }
        let code = code_of(word, request.scope);
        if code == Code::Occluded && request.op == Op::Act {
            return no(code, "The control is out of view. This press was blocked. Uncover it and ask again in the Thread.");
        }
        return no(code, reason.unwrap_or("the Mac did not do it"));
    }
    if matches!(&request.action, Some(Action::Type(_) | Action::Key(_) | Action::Scroll(_))) {
        let Some(target) = host.target.as_ref() else { return no(Code::Stale, "missing control reference") };
        let acted = &reply["evidence"]["acted"];
        if said("window") != request.window.as_deref() || said("generation") != request.generation.as_deref()
            || said("state") != Some("running") || !match &request.action {
                Some(Action::Key(_)) => acted["action"] == "key",
                Some(Action::Scroll(lines)) => acted["action"] == "scroll" && acted["lines"] == *lines,
                _ => acted["action"] == "set_value",
            } || acted["verified"] != true
            || acted["replay"] != false || acted["element"].as_object().is_none_or(|element| target_of(element, false) != *target)
        {
            let mut stopped = Response::no(Code::Failed, "the control change could not be confirmed");
            stopped.evidence = Some(json!({"sent":true,"verified":false}));
            return stopped.to_value();
        }
    }
    let default_reason = if matches!(&request.action, Some(Action::Type(_))) { "field value confirmed" } else { done_words(request.op) };
    let mut response = Response::yes(reason.unwrap_or(default_reason));
    response.window = said("window").map(str::to_string);
    response.generation = said("generation").map(str::to_string);
    response.frame = said("frame").map(str::to_string);
    if request.op != Op::Show && evidence.is_some_and(|facts| facts.contains_key("highlight")) {
        return no(Code::Failed, "unexpected highlight outside a show");
    }
    if request.op == Op::Show {
        let highlight = evidence.and_then(|facts| facts.get("highlight"));
        if evidence.is_some_and(|facts| facts.contains_key("element") || facts.contains_key("acted"))
            || !request.selector.as_ref().zip(highlight).is_some_and(|(selector, mark)| super::confirms_mark(selector, mark))
        {
            return no(Code::Stale, "the mark does not identify the requested element");
        }
    }
    let mut facts = facts_of(evidence);
    if matches!(&request.action, Some(Action::Type(_) | Action::Key(_) | Action::Scroll(_))) {
        facts.insert("verified".into(), json!(true));
    }
    if request.scope == Scope::Display {
        if request.op == Op::Preview {
            // A screen has no elements: the look names which screen it is, and that is its tree.
            response.tree = Some(json!({ "role": "display", "name": said("app").unwrap_or("Screen") }));
        }
    } else if let Some(outline) = map.get("tree").and_then(Value::as_str) {
        response.tree = outline::parse(outline, said("title").unwrap_or_default());
        if let (Some(tree), Some(flags)) = (response.tree.as_mut(),
            evidence.and_then(|e| e.get("protected_refs")).and_then(Value::as_object)) {
            fn mark(node: &mut Value, flags: &serde_json::Map<String, Value>, parent: bool) {
                // parse groups sibling roots under a synthetic window. It is
                // never a target and has no corresponding native protection flag.
                let mut secure = parent;
                if let Some(key) = node.get("ref").and_then(Value::as_str) {
                    secure |= node["secure"] == true || flags.get(key).and_then(Value::as_bool) != Some(false);
                    node["secure"] = json!(secure);
                }
                if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
                    for child in children { mark(child, flags, secure); }
                }
            }
            mark(tree, flags, false);
        }
    }
    if request.image {
        match picture_of(request, host, evidence) {
            Ok(picture) => {
                facts.insert("image".to_string(), picture);
                facts.insert("masked".to_string(), json!(true));
            }
            Err(refusal) => return Response::from(refusal).to_value(),
        }
    }
    response.evidence = Some(Value::Object(facts));
    response.to_value()
}

/// The picture of a window or of a screen as it may go to an agent: bytes with a size and nothing else, of what the lease is of and of the frame that was asked for,
/// within the bound of the ask, and only when the Mac says that nothing protected was in view (`masked`), and for a screen also that the person said yes to showing it to
/// this agent (`agreed`). A path, a file or any other word of the Mac's that rides along with it is left behind. What the Mac pictured is never taken for what was lent:
/// another window or screen, or another generation of it, ends the lease, and another frame is stale.
fn picture_of(request: &Request, host: &Host, evidence: Option<&Map<String, Value>>) -> Result<Value, Refusal> {
    let what = what_is(request.scope);
    let nothing = |why: &str| Refusal::new(Code::Failed, format!("the Mac's picture of the {what} is not given: {why}"));
    let Some(evidence) = evidence else { return Err(nothing("the Mac gave none")) };
    let Some(lease) = &host.lease else { return Err(Refusal::new(Code::NoLease, format!("a picture is of a {what} that is lent: there is no lease"))) };
    let text = |key: &str| evidence.get(key).and_then(Value::as_str);
    for (said, lent, name) in [(text("window"), &lease.window, "window"), (text("generation"), &lease.generation, "generation")] {
        match said {
            Some(said) if said == lent => {}
            Some(_) => {
                return Err(Refusal::new(Code::WindowGone, format!("the Mac pictured another {what}, or another {name} of it, than the one that is lent: the lease is over")));
            }
            None => return Err(nothing(&format!("it did not say which {name} it pictured"))),
        }
    }
    if text("frame").is_none() || text("frame") != request.frame.as_deref() {
        return Err(Refusal::new(Code::Stale, format!("the Mac pictured another frame of the {what} than the one that was asked for: look again")));
    }
    let says = |key: &str| evidence.get(key).and_then(Value::as_bool) == Some(true);
    if !says("masked") {
        return Err(nothing("it did not say that nothing protected was in view"));
    }
    // The person's yes to a screen is said by the Mac; the yes to a window is the lease, so a Mac that says nothing of one is not refused, but one that says that the
    // person did not agree is.
    let agreed = evidence.get("agreed").and_then(Value::as_bool);
    if agreed == Some(false) || (request.scope == Scope::Display && agreed != Some(true)) {
        return Err(nothing("it did not say that the person said yes to showing it to this agent"));
    }
    let image = evidence.get("image").and_then(Value::as_object);
    let field = |key: &str| image.and_then(|image| image.get(key));
    let (mime, data) = (field("mime").and_then(Value::as_str), field("data").and_then(Value::as_str));
    let (width, height) = (field("width").and_then(Value::as_u64), field("height").and_then(Value::as_u64));
    let (Some(mime), Some(data), Some(width), Some(height)) = (mime, data, width, height) else {
        return Err(nothing("it did not come as bytes with a size"));
    };
    let base64 = !data.is_empty() && data.len() % 4 == 0 && data.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='));
    if mime != "image/png" || !base64 || width == 0 || height == 0 {
        return Err(nothing("it is not a PNG as bytes with a size"));
    }
    let bound = bound_of(request);
    if width > u64::from(bound.side) || height > u64::from(bound.side) || weight_of(data) > bound.bytes || data.len() > MOST_IMAGE_BYTES {
        return Err(nothing("it is larger or heavier than the agent can take"));
    }
    Ok(json!({ "mime": mime, "width": width, "height": height, "data": data }))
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
        out.insert("target".to_string(), target_of(element, cfg!(all(windows, feature = "windows-automation")) && element.contains_key("viewport")));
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
    let numbers: Vec<f64> = element.get("viewport").or_else(|| element.get("screen"))?.as_array()?.iter().map(Value::as_f64).collect::<Option<_>>()?;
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

/// The controller's word for a code of the Mac's adapter: what it has no word for is `failed`, and the Mac's own words, which are the reason, say the rest. A screen that is
/// gone or is set up otherwise is not the one the person said yes to: for a screen that is `window_gone`, which ends the lease (a window that was looked at again is only stale).
fn code_of(word: &str, scope: Scope) -> Code {
    match word {
        "off_screen" | "display_changed" if scope == Scope::Display => Code::WindowGone,
        "needs_approval" => Code::NeedsApproval,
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
        "occluded" => Code::Occluded,
        "no_element" => Code::NotFound,
        "secret_field" | "secret_in_view" => Code::Protected,
        _ => Code::Failed,
    }
}

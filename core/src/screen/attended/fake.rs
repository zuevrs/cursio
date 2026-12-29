//! A window that is not one: what a backend does, in memory, for the tests of the controller and of whatever is wired to it.
//!
//! It speaks the version-1 boundary as a real backend must: it refuses a request that the controller did not forward (no `host`), says the window's
//! facts, tells a tree with a frame, resolves a selector to one element or says why not, refuses a stale frame or generation at the moment of the action,
//! and writes down what it was made to do. Nothing here is a screen, a process or a permission.

use super::{Adapter, Code, Host};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// One element of the window.
#[derive(Clone, Debug)]
pub struct Element {
    pub role: String,
    pub name: String,
    pub secure: bool,
    /// The elements around it as `(role, name)`, outermost first.
    pub within: Vec<(String, String)>,
    /// The corner of the rectangle that it is drawn in, if it was told where: the elements that were not stand in one place.
    pub place: Option<(f64, f64)>,
}

impl Element {
    pub fn new(role: &str, name: &str) -> Element {
        Element { role: role.to_string(), name: name.to_string(), secure: false, within: Vec::new(), place: None }
    }

    /// The element is drawn with its corner at `(x, y)`.
    pub fn at(mut self, x: f64, y: f64) -> Element {
        self.place = Some((x, y));
        self
    }

    pub fn secure(mut self) -> Element {
        self.secure = true;
        self
    }

    pub fn within(mut self, role: &str, name: &str) -> Element {
        self.within.push((role.to_string(), name.to_string()));
        self
    }
}

struct Inner {
    app: String,
    bundle: Option<String>,
    pid: i32,
    window: String,
    generation: u32,
    frame: u32,
    gone: bool,
    elements: Vec<Element>,
    silent: bool,
    /// Working an element leaves the window as it was seen.
    steady: bool,
    /// The tree it tells instead of the one it makes from its elements.
    tree: Option<Value>,
    /// The picture it puts into every look, asked for or not.
    picture: Option<Value>,
    /// Whether it says that it hid what is protected in a picture (`evidence.masked`), in the look that asked for one.
    masked: bool,
    /// What it says of the element it marked, `evidence.target` of the reply to a point, as a window that draws its own mark does.
    marked: Option<Value>,
    seen: Vec<Value>,
    clicks: Vec<String>,
    /// The elements that another window is in front of: a press on one is refused and nothing is pressed.
    covered: Vec<String>,
    shown: Vec<String>,
    typed: Vec<(String, String)>,
    /// Whether it puts keys into the window. A window that cannot take a key refuses it, and the fixture is one until it is told to take them.
    keys: bool,
    /// The keys it took, with the name of the element that they were aimed at.
    keyed: Vec<(String, Vec<String>)>,
    stops: u32,
    pauses: u32,
    resumes: u32,
    /// What happens, with nothing of the fake held, once it has answered an op of the word: a hand on the mouse, a window that closes, a lease that is taken back.
    after: Vec<(String, Arc<dyn Fn() + Send + Sync>)>,
}

/// The fake backend: one window, a few elements, and a record of what reached it.
pub struct Fake {
    inner: Mutex<Inner>,
}

fn locked(inner: &Mutex<Inner>) -> std::sync::MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn no(code: Code, reason: &str) -> Value {
    json!({ "v": 1, "ok": false, "code": code.word(), "reason": reason })
}

impl Fake {
    /// A window `w1` of `app` with a Save and a Delete button, a Name field and a Password field.
    pub fn new(app: &str) -> Fake {
        Fake {
            inner: Mutex::new(Inner {
                app: app.to_string(),
                bundle: None,
                pid: 4242,
                window: "w1".to_string(),
                generation: 1,
                frame: 1,
                gone: false,
                elements: vec![
                    Element::new("button", "Save").within("toolbar", "Main"),
                    Element::new("button", "Delete").within("toolbar", "Main"),
                    Element::new("textfield", "Name"),
                    Element::new("textfield", "Password").secure(),
                ],
                silent: false,
                steady: false,
                tree: None,
                picture: None,
                masked: false,
                marked: None,
                seen: Vec::new(),
                clicks: Vec::new(),
                covered: Vec::new(),
                shown: Vec::new(),
                typed: Vec::new(),
                keys: false,
                keyed: Vec::new(),
                stops: 0,
                pauses: 0,
                resumes: 0,
                after: Vec::new(),
            }),
        }
    }

    pub fn with_pid(self, pid: i32) -> Fake {
        locked(&self.inner).pid = pid;
        self
    }

    pub fn with_bundle(self, bundle: &str) -> Fake {
        locked(&self.inner).bundle = Some(bundle.to_string());
        self
    }

    /// A backend that does not say whether an element is a secure field.
    pub fn with_silent_facts(self) -> Fake {
        locked(&self.inner).silent = true;
        self
    }

    /// A window that does not change when it is worked: the frame stays, so that nothing but the person's yes stands between a second ask and a second click.
    pub fn with_steady_frames(self) -> Fake {
        locked(&self.inner).steady = true;
        self
    }

    /// A window that takes the keys that are pressed in it, as a real one does.
    pub fn with_keys(self) -> Fake {
        locked(&self.inner).keys = true;
        self
    }

    /// Whether the window takes keys from now on: a window that stops taking them while it is worked, because the app is busy or the person has the keyboard, refuses them as the fixture does.
    pub fn take_keys(&self, takes: bool) {
        locked(&self.inner).keys = takes;
    }

    /// A backend that tells this tree of its window.
    pub fn with_tree(self, tree: Value) -> Fake {
        locked(&self.inner).tree = Some(tree);
        self
    }

    /// A backend that puts a picture of `chars` characters into every look, as a careless one does.
    pub fn with_picture(self, chars: usize) -> Fake {
        locked(&self.inner).picture = Some(json!({ "mime": "image/png", "width": 4, "height": 3, "data": "A".repeat(chars), "note": "extra" }));
        self
    }

    /// A backend that says that it hid what is protected in the pictures it makes, as one that is asked for a picture of a whole display has to.
    pub fn with_masked(self) -> Fake {
        locked(&self.inner).masked = true;
        self
    }

    /// A backend that answers a point with this word of the element it marked, and where.
    pub fn with_mark(self, facts: Value) -> Fake {
        locked(&self.inner).marked = Some(facts);
        self
    }

    pub fn with_element(self, element: Element) -> Fake {
        locked(&self.inner).elements.push(element);
        self
    }

    /// Once the fake has answered a request of `op`, and with nothing of it held, `hook` runs: what the world does while the controller is still in the middle of that request.
    pub fn after(&self, op: &str, hook: impl Fn() + Send + Sync + 'static) {
        locked(&self.inner).after.push((op.to_string(), Arc::new(hook)));
    }

    /// The window's content changed: what was seen is old.
    pub fn change(&self) {
        locked(&self.inner).frame += 1;
    }

    /// A fresh build that no longer has the element called `name`.
    pub fn without(&self, name: &str) {
        locked(&self.inner).elements.retain(|element| element.name != name);
    }

    /// A fresh build that has one more element.
    pub fn add(&self, element: Element) {
        locked(&self.inner).elements.push(element);
    }

    /// A fresh build that lays its elements out in another order: a reference of the old tree points elsewhere.
    pub fn reverse(&self) {
        locked(&self.inner).elements.reverse();
    }

    /// The window was closed and another with the same number opened: a new generation.
    pub fn recreate(&self) {
        let mut me = locked(&self.inner);
        me.generation += 1;
        me.frame += 1;
    }

    pub fn close(&self) {
        locked(&self.inner).gone = true;
    }

    /// Another window is in front of the element called `name`: a press on it is refused and nothing is pressed, as the Mac's adapter says it (`occluded`, which the link tells as `failed`).
    pub fn cover(&self, name: &str) {
        locked(&self.inner).covered.push(name.to_string());
    }

    /// The window that was in front of the element called `name` moved away.
    pub fn uncover(&self, name: &str) {
        locked(&self.inner).covered.retain(|covered| covered != name);
    }

    /// The person lends another window of the app, and it is that one that is there now (the same fixture, under another number): a lease for the window that was
    /// there before is for another window than this, and lending the first again is lending the window that it was.
    pub fn move_to(&self, window: &str) {
        let mut me = locked(&self.inner);
        me.window = window.to_string();
        me.generation += 1;
        me.frame += 1;
    }

    pub fn clicks(&self) -> Vec<String> {
        locked(&self.inner).clicks.clone()
    }

    pub fn shown(&self) -> Vec<String> {
        locked(&self.inner).shown.clone()
    }

    pub fn typed(&self) -> Vec<(String, String)> {
        locked(&self.inner).typed.clone()
    }

    /// The keys that it took, in order, with the name of the element that they were aimed at.
    pub fn keyed(&self) -> Vec<(String, Vec<String>)> {
        locked(&self.inner).keyed.clone()
    }

    pub fn stops(&self) -> u32 {
        locked(&self.inner).stops
    }

    pub fn pauses(&self) -> u32 {
        locked(&self.inner).pauses
    }

    pub fn resumes(&self) -> u32 {
        locked(&self.inner).resumes
    }

    /// Every request that came in, in order.
    pub fn seen(&self) -> Vec<Value> {
        locked(&self.inner).seen.clone()
    }

    /// The ops of what came in, in order.
    pub fn ops(&self) -> Vec<String> {
        self.seen().iter().filter_map(|request| request["op"].as_str().map(str::to_string)).collect()
    }
}

fn same_role(have: &str, asked: &str) -> bool {
    let trim = |role: &str| role.trim_start_matches("AX").to_ascii_lowercase();
    trim(have) == trim(asked)
}

impl Inner {
    fn facts(&self) -> Value {
        json!({ "app": self.app, "bundle": self.bundle, "pid": self.pid, "title": "Fixture" })
    }

    fn tree(&self) -> Value {
        if let Some(tree) = &self.tree {
            return tree.clone();
        }
        let children: Vec<Value> = self
            .elements
            .iter()
            .enumerate()
            .map(|(at, element)| json!({ "ref": format!("e{at}"), "role": element.role, "name": element.name }))
            .collect();
        json!({ "role": "window", "name": "Fixture", "children": children })
    }

    fn find(&self, selector: &Value) -> Result<&Element, Value> {
        if let Some(reference) = selector.get("ref").and_then(Value::as_str) {
            let at = reference.strip_prefix('e').and_then(|at| at.parse::<usize>().ok());
            return at.and_then(|at| self.elements.get(at)).ok_or_else(|| no(Code::NotFound, "no such element in this frame"));
        }
        let role = selector.get("role").and_then(Value::as_str);
        let name = selector.get("name").and_then(Value::as_str);
        let around: Vec<(Option<&str>, Option<&str>)> = selector
            .get("within")
            .and_then(Value::as_array)
            .map(|list| list.iter().map(|one| (one["role"].as_str(), one["name"].as_str())).collect())
            .unwrap_or_default();
        let hits: Vec<&Element> = self
            .elements
            .iter()
            .filter(|element| role.is_none_or(|role| same_role(&element.role, role)) && name.is_none_or(|name| element.name == name))
            .filter(|element| {
                around.iter().all(|(role, name)| {
                    element.within.iter().any(|(have_role, have_name)| {
                        role.is_none_or(|role| same_role(have_role, role)) && name.is_none_or(|name| have_name == name)
                    })
                })
            })
            .collect();
        if let Some(nth) = selector.get("nth").and_then(Value::as_u64) {
            return hits.get(nth as usize).copied().ok_or_else(|| no(Code::NotFound, "no such element"));
        }
        match hits.len() {
            0 => Err(no(Code::NotFound, "no element is like that")),
            1 => Ok(hits[0]),
            _ => Err(no(Code::Ambiguous, "more than one element is like that")),
        }
    }

    fn window_is(&self, request: &Value) -> Result<(), Value> {
        if self.gone {
            return Err(no(Code::WindowGone, "the window is closed"));
        }
        match request["window"].as_str() {
            Some(window) if window != self.window => Err(no(Code::WrongWindow, "that is another window")),
            _ => Ok(()),
        }
    }

    /// The reply, with the window's identity and the frame it shows now.
    fn with_seen(&self, mut reply: Value) -> Value {
        if let Some(map) = reply.as_object_mut() {
            map.insert("window".to_string(), json!(self.window));
            map.insert("generation".to_string(), json!(format!("g{}", self.generation)));
            map.insert("frame".to_string(), json!(format!("f{}", self.frame)));
        }
        reply
    }

    fn preview(&self, request: &Value) -> Value {
        if let Err(refusal) = self.window_is(request) {
            return refusal;
        }
        let mut evidence = json!({ "window": self.facts() });
        if let Some(selector) = request.get("selector") {
            match self.find(selector) {
                Ok(element) => {
                    let (x, y) = element.place.unwrap_or((10.0, 20.0));
                    evidence["target"] = json!({
                        "role": element.role, "name": element.name, "secure": element.secure, "enabled": true,
                        "rect": { "x": x, "y": y, "w": 80.0, "h": 24.0 },
                    });
                    if self.silent
                        && let Some(facts) = evidence["target"].as_object_mut()
                    {
                        facts.remove("secure");
                    }
                }
                Err(refusal) => return refusal,
            }
        }
        if let Some(picture) = &self.picture {
            evidence["image"] = picture.clone();
            if self.masked && request.get("image").is_some() {
                evidence["masked"] = json!(true);
            }
        }
        self.with_seen(json!({ "v": 1, "ok": true, "reason": "seen", "tree": self.tree(), "evidence": evidence }))
    }

    /// The backend's own check at the moment of the action, whatever the controller has already said.
    fn current(&self, request: &Value) -> Result<(), Value> {
        self.window_is(request)?;
        let generation = format!("g{}", self.generation);
        let frame = format!("f{}", self.frame);
        if request["generation"].as_str() != Some(generation.as_str()) || request["frame"].as_str() != Some(frame.as_str()) {
            return Err(no(Code::Stale, "the window is not as it was seen"));
        }
        Ok(())
    }

    fn act(&mut self, request: &Value) -> Value {
        if let Err(refusal) = self.current(request) {
            return refusal;
        }
        let selector = request.get("selector").cloned().unwrap_or(Value::Null);
        let (name, secure) = match self.find(&selector) {
            Ok(element) => (element.name.clone(), element.secure),
            Err(refusal) => return refusal,
        };
        let action = request.get("action").cloned().unwrap_or(Value::Null);
        match action["kind"].as_str() {
            Some("click") if self.covered.contains(&name) => {
                return no(Code::Failed, "the element is covered by another window, or has no place that could be seen: nothing is pressed under it");
            }
            Some("click") => self.clicks.push(name),
            Some("type") if secure => return no(Code::Protected, "a password is typed by hand"),
            Some("type") => self.typed.push((name, action["text"].as_str().unwrap_or_default().to_string())),
            Some("key") if secure && self.keys => return no(Code::Protected, "a password is typed by hand"),
            Some("key") if self.keys => {
                let keys = action["keys"].as_array().map(|keys| keys.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
                self.keyed.push((name, keys));
            }
            _ => return no(Code::Failed, "the fake does only click and type, and keys once it is told to take them"),
        }
        if !self.steady {
            self.frame += 1;
        }
        self.with_seen(json!({ "v": 1, "ok": true, "reason": "done", "evidence": { "after": "the window changed" } }))
    }
}

impl Adapter for Fake {
    fn handle(&self, request: &Value) -> Value {
        let reply = self.answer(request);
        let hooks: Vec<Arc<dyn Fn() + Send + Sync>> =
            locked(&self.inner).after.iter().filter(|(op, _)| request["op"].as_str() == Some(op.as_str())).map(|(_, hook)| hook.clone()).collect();
        for hook in hooks {
            hook();
        }
        reply
    }
}

impl Fake {
    fn answer(&self, request: &Value) -> Value {
        let mut me = locked(&self.inner);
        me.seen.push(request.clone());
        // A backend takes no word from anybody but the controller: with no host beside the request it does nothing.
        let Some(host) = Host::of(request) else { return no(Code::Failed, "the controller did not vouch for this request") };
        match request["op"].as_str() {
            Some("preview") => me.preview(request),
            Some("show") => {
                if let Err(refusal) = me.current(request) {
                    return refusal;
                }
                match me.find(&request["selector"]) {
                    Ok(element) => {
                        let name = element.name.clone();
                        me.shown.push(name);
                        match &me.marked {
                            Some(facts) => json!({ "v": 1, "ok": true, "reason": "pointed at it", "evidence": { "target": facts } }),
                            None => json!({ "v": 1, "ok": true, "reason": "pointed at it" }),
                        }
                    }
                    Err(refusal) => refusal,
                }
            }
            Some("act") if host.caller == super::Caller::Agent || host.caller == super::Caller::Person => me.act(request),
            Some("pause") => {
                me.pauses += 1;
                json!({ "v": 1, "ok": true, "reason": "queued input dropped" })
            }
            Some("stop") => {
                me.stops += 1;
                json!({ "v": 1, "ok": true, "reason": "queued input dropped" })
            }
            Some("resume") => {
                me.resumes += 1;
                match me.window_is(request) {
                    Err(refusal) => refusal,
                    Ok(()) => me.with_seen(json!({ "v": 1, "ok": true, "reason": "the window is there" })),
                }
            }
            _ => no(Code::BadRequest, "the fake does not know that op"),
        }
    }
}

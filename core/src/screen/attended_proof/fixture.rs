//! The fixture app, as a model: a small window of someone else's app, in two builds, that speaks the version-1 boundary as a real backend must.
//!
//! The real one is `tools/attended/fixture` (Swift, not part of this crate): the same elements under the same names, built twice. What a unit test
//! can show of a window is shown here, with nothing on the screen; what only a window can show is for the scripts beside the real fixture.
//!
//! The two builds are one app before and after a code correction, and they differ the way a fresh build of a real app does:
//! - Build A keeps the typed name out of the status line when it saves: the defect that a Thread is asked to find and mend.
//! - Build B has it mended, but the same loss has moved: the name is gone from its field after a save. Its buttons are renamed and sit in another
//!   container, and its save is switched off while there is no name, so a step that was recorded on A names nothing on B, and a step that was
//!   remembered by a place or a `ref` points at something else.
//! - A fresh build is a new window: another number, another process, and no frame of the old one is ever given out again.
//!
//! The model refuses what a backend must refuse: a request the controller did not vouch for, a window that is not the current one, a frame or a `ref`
//! that is not the current one, a password, a switched-off element, and input that was held back or whose window is not in front. Input is delivered
//! one event at a time, so that what is queued when the person takes over is dropped, as it is on the screen.

use crate::screen::attended::{Adapter, Caller, Code, Host};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// The app's name as the system lists it: both builds carry it.
pub const APP: &str = "AttendedFixture";

/// The title of its one window.
pub const TITLE: &str = "Attended Fixture";

/// Which build of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    A,
    B,
}

/// What an element is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Container,
    Button,
    Field,
    Secret,
    Label,
}

/// One element of a build's window: its identity is what it is, what it is called and what it is in; never where it is.
#[derive(Debug)]
pub struct Spec {
    pub role: &'static str,
    pub name: &'static str,
    /// The elements around it as `(role, name)`, outermost first.
    pub within: &'static [(&'static str, &'static str)],
    pub kind: Kind,
}

const fn spec(role: &'static str, name: &'static str, within: &'static [(&'static str, &'static str)], kind: Kind) -> Spec {
    Spec { role, name, within, kind }
}

static BUILD_A: [Spec; 6] = [
    spec("toolbar", "Main", &[], Kind::Container),
    spec("button", "Save", &[("toolbar", "Main")], Kind::Button),
    spec("button", "Delete", &[("toolbar", "Main")], Kind::Button),
    spec("textfield", "Name", &[], Kind::Field),
    spec("textfield", "Password", &[], Kind::Secret),
    spec("statictext", "Status", &[], Kind::Label),
];

static BUILD_B: [Spec; 6] = [
    spec("group", "Actions", &[], Kind::Container),
    spec("button", "Save changes", &[("group", "Actions")], Kind::Button),
    spec("button", "Delete", &[("group", "Actions")], Kind::Button),
    spec("textfield", "Name", &[], Kind::Field),
    spec("textfield", "Password", &[], Kind::Secret),
    spec("statictext", "Status", &[], Kind::Label),
];

impl Build {
    pub const BOTH: [Build; 2] = [Build::A, Build::B];

    pub fn word(self) -> &'static str {
        match self {
            Build::A => "a",
            Build::B => "b",
        }
    }

    /// The bundle identifier of the build: not Cursio's, and a different one for each build, so that starting one never brings the other forward.
    pub fn bundle(self) -> &'static str {
        match self {
            Build::A => "test.attended.fixture.a",
            Build::B => "test.attended.fixture.b",
        }
    }

    /// The elements of the window, in the order the tree lists them.
    pub fn layout(self) -> &'static [Spec] {
        match self {
            Build::A => &BUILD_A,
            Build::B => &BUILD_B,
        }
    }

    /// What this build calls the button that saves.
    pub fn save(self) -> &'static str {
        match self {
            Build::A => "Save",
            Build::B => "Save changes",
        }
    }

    /// The container the buttons are in: `(role, name)`.
    pub fn bar(self) -> (&'static str, &'static str) {
        match self {
            Build::A => ("toolbar", "Main"),
            Build::B => ("group", "Actions"),
        }
    }
}

/// What reached the app, in order: the proof that something was or was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Click(String),
    Key { into: String, ch: char },
}

/// What a test hooks to be told after each event of input, with how many of the act's events have been delivered.
pub type Hook = Arc<dyn Fn(usize) + Send + Sync>;

struct State {
    build: Build,
    /// How many times the app was started, and so which window it has now.
    launches: u32,
    /// How many windows were created: a window that is made again under the same number is another one.
    creations: u32,
    pid: i32,
    window: String,
    /// The numbers of windows that are gone.
    past: Vec<String>,
    /// The version of what the window shows: it moves on whenever the window changes, and never goes back, in this window or in any later one.
    frame: u32,
    gone: bool,
    in_front: bool,
    name: String,
    status: String,
    focus: Option<usize>,
    /// Counts the times input was taken back, so that input that began before is not carried on.
    cancelled: u32,
    seen: Vec<Value>,
    input: Vec<Input>,
    /// Input events that were accepted and then not made.
    dropped: u32,
    shown: Vec<String>,
    stops: u32,
    pauses: u32,
    resumes: u32,
}

fn no(code: Code, reason: &str) -> Value {
    json!({ "v": 1, "ok": false, "code": code.word(), "reason": reason })
}

fn same_role(have: &str, asked: &str) -> bool {
    let trim = |role: &str| role.trim_start_matches("AX").to_ascii_lowercase();
    trim(have) == trim(asked)
}

impl State {
    /// The processes of the fixture are numbered above any a system hands out, so that none of them is ever taken for the program that runs the tests.
    const PID_BASE: i32 = 4_000_000;

    fn started(build: Build) -> State {
        State {
            build,
            launches: 1,
            creations: 1,
            pid: State::PID_BASE + 1,
            window: "w1".to_string(),
            past: Vec::new(),
            frame: 1,
            gone: false,
            in_front: true,
            name: String::new(),
            status: "Ready".to_string(),
            focus: None,
            cancelled: 0,
            seen: Vec::new(),
            input: Vec::new(),
            dropped: 0,
            shown: Vec::new(),
            stops: 0,
            pauses: 0,
            resumes: 0,
        }
    }

    /// What a new window of the app shows.
    fn fresh(&mut self, build: Build) {
        self.build = build;
        self.gone = false;
        self.in_front = true;
        self.name.clear();
        self.status = "Ready".to_string();
        self.focus = None;
        self.frame += 1;
        // Whatever was being typed into the window before is not typed into this one.
        self.cancelled += 1;
    }

    fn generation(&self) -> String {
        format!("g{}", self.creations)
    }

    fn frame_word(&self) -> String {
        format!("f{}", self.frame)
    }

    fn facts(&self) -> Value {
        json!({ "app": APP, "bundle": self.build.bundle(), "pid": self.pid, "title": TITLE })
    }

    /// Whether the element can be worked now: the save of build B is off while there is no name.
    fn enabled(&self, at: usize) -> bool {
        !(self.build == Build::B && self.build.layout()[at].name == "Save changes" && self.name.is_empty())
    }

    fn node(&self, at: usize) -> Value {
        let spec = &self.build.layout()[at];
        let mut node = json!({ "ref": format!("f{}/e{at}", self.frame), "role": spec.role, "name": spec.name, "enabled": self.enabled(at) });
        match spec.kind {
            Kind::Field => node["value"] = json!(self.name),
            Kind::Label => node["value"] = json!(self.status),
            // A password is never read, and the tree says so rather than leave it out.
            Kind::Secret => node["secure"] = json!(true),
            Kind::Container | Kind::Button => {}
        }
        if self.focus == Some(at) {
            node["focused"] = json!(true);
        }
        node
    }

    fn tree(&self) -> Value {
        let layout = self.build.layout();
        let top: Vec<Value> = layout
            .iter()
            .enumerate()
            .filter(|(_, spec)| spec.within.is_empty())
            .map(|(at, spec)| {
                let mut node = self.node(at);
                if spec.kind == Kind::Container {
                    let inside: Vec<Value> = layout
                        .iter()
                        .enumerate()
                        .filter(|(_, other)| other.within == [(spec.role, spec.name)])
                        .map(|(at, _)| self.node(at))
                        .collect();
                    node["children"] = Value::Array(inside);
                }
                node
            })
            .collect();
        json!({ "role": "window", "name": TITLE, "children": top })
    }

    fn target(&self, at: usize) -> Value {
        let spec = &self.build.layout()[at];
        json!({ "role": spec.role, "name": spec.name, "secure": spec.kind == Kind::Secret, "enabled": self.enabled(at) })
    }

    /// The reply, with the window's identity and the frame it shows now.
    fn with_seen(&self, mut reply: Value) -> Value {
        if let Some(map) = reply.as_object_mut() {
            map.insert("window".to_string(), json!(self.window));
            map.insert("generation".to_string(), json!(self.generation()));
            map.insert("frame".to_string(), json!(self.frame_word()));
        }
        reply
    }

    fn window_is(&self, request: &Value) -> Result<(), Value> {
        if self.gone {
            return Err(no(Code::WindowGone, "the window is closed"));
        }
        match request["window"].as_str() {
            Some(window) if window == self.window => Ok(()),
            Some(window) if self.past.iter().any(|old| old == window) => {
                Err(no(Code::WindowGone, "that window is gone: the app was started again"))
            }
            Some(_) => Err(no(Code::WrongWindow, "that is not a window of this app")),
            None => Ok(()),
        }
    }

    /// The backend's own check at the moment of the action, whatever the controller has already said.
    fn current(&self, request: &Value) -> Result<(), Value> {
        self.window_is(request)?;
        if request["generation"].as_str() != Some(self.generation().as_str()) || request["frame"].as_str() != Some(self.frame_word().as_str()) {
            return Err(no(Code::Stale, "the window is not as it was seen"));
        }
        Ok(())
    }

    /// The one element a selector names in this frame, or why it names none.
    fn find(&self, selector: &Value) -> Result<usize, Value> {
        let layout = self.build.layout();
        if let Some(reference) = selector.get("ref").and_then(Value::as_str) {
            let parsed = reference.strip_prefix('f').and_then(|rest| rest.split_once("/e")).and_then(|(frame, at)| {
                Some((frame.parse::<u32>().ok()?, at.parse::<usize>().ok()?))
            });
            let Some((frame, at)) = parsed else { return Err(no(Code::NotFound, "no such element in this frame")) };
            if frame != self.frame {
                return Err(no(Code::Stale, "that element was shown in an older frame: look again"));
            }
            return if at < layout.len() { Ok(at) } else { Err(no(Code::NotFound, "no such element in this frame")) };
        }
        let role = selector.get("role").and_then(Value::as_str);
        let name = selector.get("name").and_then(Value::as_str);
        let around: Vec<(Option<&str>, Option<&str>)> = selector
            .get("within")
            .and_then(Value::as_array)
            .map(|list| list.iter().map(|one| (one["role"].as_str(), one["name"].as_str())).collect())
            .unwrap_or_default();
        let hits: Vec<usize> = layout
            .iter()
            .enumerate()
            .filter(|(_, spec)| role.is_none_or(|role| same_role(spec.role, role)) && name.is_none_or(|name| spec.name == name))
            .filter(|(_, spec)| {
                around.iter().all(|(role, name)| {
                    spec.within.iter().any(|(have_role, have_name)| {
                        role.is_none_or(|role| same_role(have_role, role)) && name.is_none_or(|name| have_name == &name)
                    })
                })
            })
            .map(|(at, _)| at)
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

    fn preview(&self, request: &Value) -> Value {
        if let Err(refusal) = self.window_is(request) {
            return refusal;
        }
        let mut evidence = json!({ "window": self.facts() });
        if let Some(selector) = request.get("selector") {
            match self.find(selector) {
                Ok(at) => evidence["target"] = self.target(at),
                Err(refusal) => return refusal,
            }
        }
        self.with_seen(json!({ "v": 1, "ok": true, "reason": "seen", "tree": self.tree(), "evidence": evidence }))
    }

    fn show(&mut self, request: &Value) -> Value {
        if let Err(refusal) = self.current(request) {
            return refusal;
        }
        match self.find(&request["selector"]) {
            Ok(at) => {
                self.shown.push(self.build.layout()[at].name.to_string());
                json!({ "v": 1, "ok": true, "reason": "pointed at it" })
            }
            Err(refusal) => refusal,
        }
    }

    /// A press of the button, as the app does it. Build A leaves the name out of the status; build B has that mended, and loses it from the field.
    fn press(&mut self, at: usize) {
        let name = self.build.layout()[at].name;
        self.input.push(Input::Click(name.to_string()));
        match (self.build, name) {
            (Build::A, "Save") => self.status = "Saved: ".to_string(),
            (Build::B, "Save changes") => {
                self.status = format!("Saved: {}", self.name);
                self.name.clear();
            }
            (_, "Delete") => {
                self.name.clear();
                self.status = "Deleted".to_string();
            }
            _ => {}
        }
        self.frame += 1;
    }

    fn key(&mut self, at: usize, ch: char) {
        self.input.push(Input::Key { into: self.build.layout()[at].name.to_string(), ch });
        self.name.push(ch);
        self.frame += 1;
    }

    /// Input is taken back: what was accepted and not yet made is not made.
    fn take_back(&mut self) {
        self.cancelled += 1;
    }
}

/// The fixture: one window of an app in one of its builds, and a record of what reached it.
pub struct Fixture {
    inner: Mutex<State>,
    after_input: Mutex<Option<Hook>>,
}

impl Fixture {
    /// The app, started in `build`.
    pub fn new(build: Build) -> Fixture {
        Fixture { inner: Mutex::new(State::started(build)), after_input: Mutex::new(None) }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.inner.locked()
    }

    // ---- what happens to the app, as it does in the world --------------------------------------------------------

    /// A fresh build is started: a new process and a new window with another number, and the old one is gone.
    pub fn relaunch(&self, build: Build) {
        let mut me = self.state();
        let old = me.window.clone();
        me.past.push(old);
        me.launches += 1;
        me.creations += 1;
        me.pid = State::PID_BASE + me.launches as i32;
        me.window = format!("w{}", me.launches);
        me.fresh(build);
    }

    /// The window is closed and another opens under the same number: the number alone does not say which it is.
    pub fn reopen(&self) {
        let mut me = self.state();
        me.creations += 1;
        let build = me.build;
        me.fresh(build);
    }

    pub fn close(&self) {
        self.state().gone = true;
    }

    /// Something other than the agent changed what the window shows: what was seen is old.
    pub fn change(&self) {
        self.state().frame += 1;
    }

    /// Another app came in front of the window.
    pub fn lose_focus(&self) {
        self.state().in_front = false;
    }

    pub fn bring_front(&self) {
        self.state().in_front = true;
    }

    /// The person types into the Name field by hand, which is not input of the boundary and takes nothing back by itself.
    pub fn person_types(&self, text: &str) {
        let mut me = self.state();
        me.name.push_str(text);
        me.frame += 1;
    }

    /// Told after each event of input an `act` makes, outside every lock of the fixture, so that the hook may do what a person does.
    pub fn after_input(&self, hook: impl Fn(usize) + Send + Sync + 'static) {
        *self.after_input.locked() = Some(Arc::new(hook));
    }

    fn told_input(&self, delivered: usize) {
        let hook = self.after_input.locked().clone();
        if let Some(hook) = hook {
            hook(delivered);
        }
    }

    // ---- what a test reads ---------------------------------------------------------------------------------------

    pub fn build(&self) -> Build {
        self.state().build
    }

    /// The number of the window the app has now.
    pub fn window(&self) -> String {
        self.state().window.clone()
    }

    pub fn pid(&self) -> i32 {
        self.state().pid
    }

    pub fn name(&self) -> String {
        self.state().name.clone()
    }

    pub fn status(&self) -> String {
        self.state().status.clone()
    }

    /// Every event of input that reached the app, in order.
    pub fn input(&self) -> Vec<Input> {
        self.state().input.clone()
    }

    /// The buttons that were pressed, in order.
    pub fn clicks(&self) -> Vec<String> {
        self.input()
            .into_iter()
            .filter_map(|input| match input {
                Input::Click(name) => Some(name),
                Input::Key { .. } => None,
            })
            .collect()
    }

    /// What was typed into the fields, in order.
    pub fn typed(&self) -> String {
        self.input()
            .into_iter()
            .filter_map(|input| match input {
                Input::Key { ch, .. } => Some(ch),
                Input::Click(_) => None,
            })
            .collect()
    }

    /// Input events that were accepted and then not made.
    pub fn dropped(&self) -> u32 {
        self.state().dropped
    }

    pub fn shown(&self) -> Vec<String> {
        self.state().shown.clone()
    }

    pub fn stops(&self) -> u32 {
        self.state().stops
    }

    pub fn pauses(&self) -> u32 {
        self.state().pauses
    }

    pub fn resumes(&self) -> u32 {
        self.state().resumes
    }

    /// Every request that came in, in order.
    pub fn seen(&self) -> Vec<Value> {
        self.state().seen.clone()
    }

    /// The ops of what came in, in order.
    pub fn ops(&self) -> Vec<String> {
        self.seen().iter().filter_map(|request| request["op"].as_str().map(str::to_string)).collect()
    }

    // ---- input ---------------------------------------------------------------------------------------------------

    fn act(&self, request: &Value, host: &Host) -> Value {
        if host.caller == Caller::Bot {
            return no(Code::BotPrepares, "a bot prepares and does not work a window");
        }
        let action = request["action"].clone();
        let (at, begun) = {
            let me = self.state();
            if let Err(refusal) = me.current(request) {
                return refusal;
            }
            let at = match me.find(&request["selector"]) {
                Ok(at) => at,
                Err(refusal) => return refusal,
            };
            if !me.enabled(at) {
                return no(Code::Failed, "that element is switched off: nothing was done");
            }
            (at, me.cancelled)
        };
        match action["kind"].as_str() {
            Some("click") => self.click(at, begun),
            Some("type") => self.type_text(at, begun, action["text"].as_str().unwrap_or_default()),
            Some("focus") => {
                let mut me = self.state();
                me.focus = Some(at);
                me.frame += 1;
                me.with_seen(json!({ "v": 1, "ok": true, "reason": "done", "evidence": { "after": "the focus moved" } }))
            }
            _ => no(Code::Failed, "the fixture does only click, type and focus"),
        }
    }

    /// Whether input may be made now: not when it was taken back after it began, and not into a window that is not in front.
    fn held(me: &mut State, begun: u32, left: usize) -> Option<Value> {
        let why = if me.cancelled != begun {
            "held back: the rest of the input was not made"
        } else if !me.in_front {
            "the window is not in front: the rest of the input was not made"
        } else {
            return None;
        };
        me.dropped += left as u32;
        Some(no(Code::Paused, why))
    }

    fn click(&self, at: usize, begun: u32) -> Value {
        let reply = {
            let mut me = self.state();
            if let Some(held) = Fixture::held(&mut me, begun, 1) {
                return held;
            }
            me.press(at);
            me.with_seen(json!({ "v": 1, "ok": true, "reason": "done", "evidence": { "after": "the window changed" } }))
        };
        self.told_input(1);
        reply
    }

    fn type_text(&self, at: usize, begun: u32, text: &str) -> Value {
        {
            let mut me = self.state();
            match me.build.layout()[at].kind {
                Kind::Secret => return no(Code::Protected, "a password is typed by hand"),
                Kind::Field => {}
                Kind::Container | Kind::Button | Kind::Label => return no(Code::Failed, "that is not a field: nothing was typed"),
            }
            me.focus = Some(at);
        }
        let total = text.chars().count();
        for (done, ch) in text.chars().enumerate() {
            {
                let mut me = self.state();
                if let Some(held) = Fixture::held(&mut me, begun, total - done) {
                    return held;
                }
                me.key(at, ch);
            }
            self.told_input(done + 1);
        }
        let me = self.state();
        me.with_seen(json!({ "v": 1, "ok": true, "reason": "done", "evidence": { "typed": total } }))
    }
}

impl Adapter for Fixture {
    fn handle(&self, request: &Value) -> Value {
        self.state().seen.push(request.clone());
        // A backend takes no word from anybody but the controller: with no host beside the request it does nothing.
        let Some(host) = Host::of(request) else { return no(Code::Failed, "the controller did not vouch for this request") };
        match request["op"].as_str() {
            Some("preview") => self.state().preview(request),
            Some("show") => self.state().show(request),
            Some("act") => self.act(request, &host),
            Some("pause") => {
                let mut me = self.state();
                me.pauses += 1;
                me.take_back();
                json!({ "v": 1, "ok": true, "reason": "queued input dropped" })
            }
            Some("stop") => {
                let mut me = self.state();
                me.stops += 1;
                me.take_back();
                json!({ "v": 1, "ok": true, "reason": "queued input dropped" })
            }
            Some("resume") => {
                let mut me = self.state();
                me.resumes += 1;
                match me.window_is(request) {
                    Err(refusal) => refusal,
                    Ok(()) => me.with_seen(json!({ "v": 1, "ok": true, "reason": "the window is there" })),
                }
            }
            _ => no(Code::BadRequest, "the fixture does not know that op"),
        }
    }
}

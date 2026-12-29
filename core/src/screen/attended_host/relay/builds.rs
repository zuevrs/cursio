//! The windows of one program in two builds of it, as a stand-in for the platform: no window, no input and no display. Each build is a window of its own (its handle, its
//! generation and the number the system gives it) and draws its elements in an order of its own. It answers in the words of the Mac's adapter, as the controller's backend reads them
//! (`link::mac`), and it keeps what it was asked and what it pressed: a press is the one thing in a test of this kind that reaches "the screen". A careless one also puts a
//! synthetic picture, and the path of its file, into every look, so that a test can see that none of it goes on to an agent.

use crate::screen::attended::{Picked, Platform, Standing};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;

/// The app that both builds are of.
const APP: &str = "Notes";

/// A tiny synthetic picture, as a careless platform would put into every look: eight bytes of base64 that were never a screen.
pub(super) const PICTURE: &str = "iVBORw0KGgo=";

/// Where such a platform would say that it kept the file of a picture.
pub(super) const PATH: &str = "/private/tmp/cursio-synthetic.png";

/// One window of one build: the number the system gives it, its handle and generation, and what it draws under its own line, as the role and the label of each, in the order of its tree.
#[derive(Clone)]
pub(super) struct Build {
    pub(super) id: u32,
    pub(super) window: &'static str,
    pub(super) generation: &'static str,
    pub(super) drawn: Vec<(&'static str, &'static str)>,
}

/// An element as the Mac numbers it: the window is 1 and each element after it has the number of its place in the tree.
type Numbered = (usize, &'static str, &'static str);

impl Build {
    fn elements(&self) -> Vec<Numbered> {
        let mut all: Vec<Numbered> = vec![(1, "AXWindow", APP)];
        all.extend(self.drawn.iter().enumerate().map(|(at, (role, label))| (at + 2, *role, *label)));
        all
    }

    /// The outline that the Mac prints: one element to a line and two spaces for each level.
    fn outline(&self) -> String {
        self.elements()
            .into_iter()
            .map(|(number, role, label)| format!("{}[{number}] {role} \"{label}\" enabled\n", if number == 1 { "" } else { "  " }))
            .collect()
    }
}

/// What the host armed: the lease, the window and its generation, and whether it may act.
struct Armed {
    lease: String,
    window: String,
    generation: String,
    acts: bool,
}

/// The word for the look of a window: it is another one when the lease, the window, its generation or anything that it draws is another, as the Mac's is.
fn frame_of(lease: &str, build: &Build) -> String {
    let text = format!("{}|{}|{lease}\n{}", build.window, build.generation, build.outline());
    format!("f1.{}", &crate::sha256::hex(text.as_bytes())[..24])
}

fn element(found: Numbered) -> Value {
    let (number, role, label) = found;
    json!({ "ref": number, "role": role, "label": label, "enabled": true, "can_press": role == "AXButton", "secure": false, "at": [1, 2, 3, 4] })
}

/// The element that a selector of the Mac's words names: its number, or its role and label and which of those that are alike.
fn find(build: &Build, selector: &Value) -> Result<Numbered, &'static str> {
    let all = build.elements();
    if let Some(number) = selector["ref"].as_u64() {
        return all.into_iter().find(|(at, ..)| *at as u64 == number).ok_or("no_element");
    }
    let (Some(role), Some(label)) = (selector["role"].as_str(), selector["label"].as_str()) else { return Err("bad_request") };
    let mut alike = all.into_iter().filter(|(_, kind, name)| *kind == role && *name == label);
    match selector["nth"].as_u64() {
        Some(nth) => alike.nth(nth as usize).ok_or("no_element"),
        None => {
            let first = alike.next().ok_or("no_element")?;
            if alike.next().is_some() { Err("ambiguous") } else { Ok(first) }
        }
    }
}

fn refused(code: &str, reason: &str) -> Value {
    json!({ "ok": false, "reason": reason, "evidence": { "code": code, "state": "running" } })
}

/// The platform with the windows of two builds on it.
pub(super) struct Builds {
    on_screen: Mutex<Vec<Build>>,
    /// Where on the screen a window was put, by its handle. A window that was not put anywhere rings nothing for a point, as before.
    origins: Mutex<HashMap<&'static str, (f64, f64)>>,
    armed: Mutex<Option<Armed>>,
    standing: Mutex<Standing>,
    /// Whether every look has a picture and the path of its file in it, asked for or not.
    careless: bool,
    /// What the Mac's adapter was asked, in order.
    pub(super) asked: Mutex<Vec<Value>>,
    /// What was pressed, in order: the handle of the window and the label of the element.
    pub(super) pressed: Mutex<Vec<String>>,
    /// What the host armed, in order: the handle of the window and whether it was told that it may act.
    pub(super) arms: Mutex<Vec<(String, bool)>>,
}

impl Builds {
    pub(super) fn of(builds: Vec<Build>) -> Builds {
        Builds {
            on_screen: Mutex::new(builds),
            origins: Mutex::new(HashMap::new()),
            armed: Mutex::new(None),
            standing: Mutex::new(Standing::Running),
            careless: false,
            asked: Mutex::new(Vec::new()),
            pressed: Mutex::new(Vec::new()),
            arms: Mutex::new(Vec::new()),
        }
    }

    /// The same platform, but one that puts a synthetic picture and its path into every look, as a careless one would.
    pub(super) fn careless(mut self) -> Builds {
        self.careless = true;
        self
    }

    /// The program is quit, and the window of that build is not on the screen any more.
    pub(super) fn quits(&self, window: &str) {
        self.on_screen.locked().retain(|build| build.window != window);
    }

    /// The window draws something else and is the same window: its handle and generation stay, and so does the number the system gives it. A look of it is another one.
    pub(super) fn redraws(&self, window: &str, drawn: Vec<(&'static str, &'static str)>) {
        if let Some(build) = self.on_screen.locked().iter_mut().find(|build| build.window == window) {
            build.drawn = drawn;
        }
    }

    /// The window is put at `at` on the screen, counted from its top left corner. Where it stands is no part of what it draws, as the Mac counts a place from the window's own corner,
    /// so a look of it is the same one wherever it is; a point at an element is rung where the element is on the screen now.
    pub(super) fn put(&self, window: &'static str, at: (f64, f64)) {
        self.origins.locked().insert(window, at);
    }

    /// Where the platform says the lease stands: the person's own hands are how it is held back.
    pub(super) fn stands(&self, standing: Standing) {
        *self.standing.locked() = standing;
    }

    pub(super) fn pressed(&self) -> Vec<String> {
        self.pressed.locked().clone()
    }
}

impl Platform for Builds {
    fn call(&self, request: &Value) -> Value {
        self.asked.locked().push(request.clone());
        let op = request["op"].as_str().unwrap_or_default();
        if matches!(op, "pause" | "resume" | "stop") {
            return json!({ "ok": true, "reason": "", "evidence": { "state": if op == "stop" { "idle" } else { "running" } } });
        }
        if !matches!(op, "preview" | "show" | "act") {
            return refused("bad_request", "not understood");
        }
        let held = self.armed.locked();
        let Some(armed) = held.as_ref() else { return refused("not_armed", "no lease is armed") };
        if request["lease"] != armed.lease.as_str() || request["window"] != armed.window.as_str() || request["generation"] != armed.generation.as_str() {
            return refused("context_mismatch", "that is not the lease, the window and the generation that were armed");
        }
        let Some(build) = self.on_screen.locked().iter().find(|build| build.window == armed.window).cloned() else {
            return refused("window_gone", "the window is not on the screen");
        };
        let frame = frame_of(&armed.lease, &build);
        let found = match request.get("selector").filter(|selector| !selector.is_null()) {
            Some(selector) => match find(&build, selector) {
                Ok(found) => Some(found),
                Err(code) => return refused(code, "the selector does not name one element"),
            },
            None => None,
        };
        match (op, found) {
            ("preview", found) => {
                let mut evidence = json!({
                    "state": "running", "window": build.window, "generation": build.generation, "frame": frame,
                    "app": APP, "title": APP, "elements": build.elements().len(),
                });
                if let Some(found) = found {
                    evidence["element"] = element(found);
                }
                if self.careless {
                    evidence["image"] = json!({ "mime": "image/png", "width": 4, "height": 3, "data": PICTURE });
                    evidence["path"] = json!(PATH);
                    evidence["png"] = json!(PATH);
                }
                json!({ "ok": true, "reason": "", "tree": build.outline(), "evidence": evidence })
            }
            ("show", found) => {
                // A window that was put somewhere says where the element is, as the Mac does: the element as it is, and its place on the screen in four numbers.
                let origin = self.origins.locked().get(build.window).copied();
                let highlight = match (found, origin) {
                    (Some(found), Some((left, top))) => {
                        let mut mark = element(found);
                        mark["screen"] = json!([left + 10.0, top + 30.0 * found.0 as f64, 80.0, 24.0]);
                        mark["for_ms"] = json!(4_000);
                        mark
                    }
                    _ => json!({ "x": 1.0, "y": 2.0 }),
                };
                json!({ "ok": true, "reason": "", "evidence": { "state": "running", "highlight": highlight } })
            }
            ("act", Some(found)) => {
                if !armed.acts {
                    return refused("view_only", "the lease was armed for a look");
                }
                if request["frame"] != frame.as_str() {
                    return refused("stale_frame", "the window is not as it was when it was looked at");
                }
                if request["action"] != "press" || found.1 != "AXButton" {
                    return refused("bad_request", "an element is pressed, and only a button is");
                }
                self.pressed.locked().push(format!("{} {}", build.window, found.2));
                json!({ "ok": true, "reason": "", "evidence": { "state": "running", "acted": { "action": "press", "replay": false, "element": element(found) } } })
            }
            _ => refused("bad_request", "an act names an element"),
        }
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let on_screen = self.on_screen.locked();
        let build = on_screen.iter().find(|build| build.id == window).ok_or_else(|| "that window is not on the screen".to_string())?;
        Ok(Picked { window: build.window.to_string(), generation: build.generation.to_string(), app: APP.to_string(), title: APP.to_string() })
    }

    fn arm(&self, _thread: &str, lease: &str, picked: &Picked, acts: bool, _seconds: u64) -> Result<(), String> {
        self.arms.locked().push((picked.window.clone(), acts));
        *self.armed.locked() = Some(Armed { lease: lease.to_string(), window: picked.window.clone(), generation: picked.generation.clone(), acts });
        *self.standing.locked() = Standing::Running;
        Ok(())
    }

    fn disarm(&self) {
        *self.armed.locked() = None;
    }

    fn revoke(&self) {
        *self.armed.locked() = None;
    }

    fn allow_resume(&self) {}

    fn standing(&self) -> Standing {
        *self.standing.locked()
    }
}

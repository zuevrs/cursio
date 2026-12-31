//! What stands on either side of the controller, as stand-ins that touch no window: the Mac's adapter as one window with a Save button, the platform around it that keeps
//! what the host did to it, and the agent's adapter that puts what the agent said together with what the host knows, as the real one does.

use super::{AgentPort, Door, Peek, Picked, Platform, Rect, Standing};
use crate::screen::attended_agent::mcp::says_a_host_key;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub const OUTLINE: &str = "\
[1] AXWindow \"Notes\" enabled
  [2] AXButton \"Save\" enabled at 10,8 60x24
  [3] AXTextField \"Name\" = \"Ada\" enabled at 10,40 200x24
  [4] AXSecureTextField \"Password\" = \"hunter2\" enabled at 10,80 200x24
";

/// A picture as the Mac's adapter gives one of a screen, as the smallest thing that says what it is: a tiny synthetic stand-in, never anyone's screen.
pub const SCREEN_PICTURE: &str = "iVBORw0KGgo=";

/// The bytes of the picture that the platform shows the person of a screen, as the stand-in makes it: the signature of a PNG and nothing else, never anyone's screen.
pub const PEEK_PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// The Mac's adapter as a stand-in with the part of it that matters here: one window, one frame that holds until the person is heard. It keeps what it was asked,
/// and it names the file of a picture in every look, asked for or not, so that what must never leave the link is seen not to. A screen it knows by name, with one
/// frame, and it gives the bytes of a picture of it, with the words that the person said yes and that nothing was typed, to the ask for one and to no other.
pub fn the_mac(asked: Arc<Mutex<Vec<Value>>>) -> impl Fn(&Value) -> Value + Send + Sync + 'static {
    move |request: &Value| {
        asked.locked().push(request.clone());
        let element = |number: u64, role: &str, label: &str| json!({ "ref": number, "role": role, "label": label, "enabled": true, "can_press": true, "secure": false, "at": [1, 2, 3, 4] });
        match request["op"].as_str() {
            Some("preview") if request["scope"] == "display" => {
                let mut evidence = json!({
                    "state": "running", "window": "d1.1", "generation": "c1.0000", "frame": "f1.1", "app": "Screen 1", "title": "1440 x 900 points, scale 2",
                    "display": { "at": [0, 0, 1440, 900], "scale": 2 },
                    "image": { "available": true, "path": "/private/tmp/pictures/screen.png", "width": 2, "height": 1 },
                });
                if request.get("image").is_some() {
                    evidence["image"] = json!({ "mime": "image/png", "width": 2, "height": 1, "data": SCREEN_PICTURE, "path": "/private/tmp/pictures/screen.png" });
                    evidence["masked"] = json!(true);
                    evidence["agreed"] = json!(true);
                }
                json!({ "ok": true, "reason": "", "evidence": evidence })
            }
            Some("preview") => json!({
                "ok": true, "reason": "", "tree": OUTLINE,
                "evidence": {
                    "state": "running", "window": "w1", "generation": "g1", "frame": "f1.0", "app": "Notes", "title": "Notes", "elements": 4,
                    "element": element(2, "AXButton", "Save"),
                    "image": { "available": true, "path": "/private/tmp/pictures/p1.png", "width": 800, "height": 600 },
                },
            }),
            Some("act") if request["frame"] == "f1.0" && request["selector"] == json!({ "ref": 2 }) && request["action"] == "press" => json!({
                "ok": true, "reason": "",
                "evidence": { "state": "running", "acted": { "action": "press", "replay": false, "element": element(2, "AXButton", "Save") } },
            }),
            Some("act") => json!({ "ok": false, "reason": "no such element", "evidence": { "code": "no_element", "state": "running" } }),
            Some("show") => {
                // A mark identifies the requested control for a positive duration. This window supplies no screen placement.
                let mut highlight = element(2, "AXButton", "Save");
                highlight["for_ms"] = json!(500);
                json!({ "ok": true, "reason": "", "evidence": { "state": "running", "highlight": highlight } })
            }
            Some(op @ ("pause" | "stop" | "resume")) => json!({ "ok": true, "reason": "", "evidence": { "state": if op == "stop" { "idle" } else { "running" } } }),
            _ => json!({ "ok": false, "reason": "not understood", "evidence": { "code": "bad_request", "state": "running" } }),
        }
    }
}

/// The platform: the Mac's adapter above, and a log of what the host did to the adapter that no request reaches.
pub struct Machine {
    /// What the Mac's adapter was asked.
    pub asked: Arc<Mutex<Vec<Value>>>,
    /// What the host did and what the adapter was asked, in order.
    pub log: Mutex<Vec<String>>,
    /// What `pick` says.
    pub picks: Mutex<Result<Picked, String>>,
    /// What `arm` says.
    pub arms: Mutex<Result<(), String>>,
    pub standing: Mutex<Standing>,
    /// What happens while the platform is being armed.
    pub during_arm: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// The screens that `displays` says can be lent: the system's number and a name. None until a test says so, as it is on a computer that lends none.
    pub screens: Mutex<Vec<(u32, String)>>,
    /// What `pick_display` says: a refusal, as on a computer that lends no screen, until a test says that it lends some (`lends`).
    pub screen_picks: Mutex<Result<Picked, String>>,
    /// What `display_lost` says: why the screen that is lent is gone, once a test says it is.
    pub screen_lost: Mutex<Option<String>>,
    /// What `access_lost` says: why a window that is lent cannot be read or worked any more, once a test says it cannot.
    pub access_lost: Mutex<Option<String>>,

    /// What `window_lost` says: why the window that is lent is gone, once a test says it is.
    pub window_lost: Mutex<Option<String>>,
    /// What `mark_left_behind` says: the lease whose mark of a point its window moved from under, and where the mark was, once a test says so, until `mark_left_taken` takes it in for that lease.
    pub mark_left: Mutex<Option<(String, Rect)>>,
    /// Whether the next `mark_left_taken` finds the word taken away already, as when a point that was made after the tick read it took it away first: the word is gone, and the call says that it did not take it.
    pub mark_left_beaten: Mutex<bool>,
    /// What `window_place` says: where the window stands on the screen, once a test says so. None, as on a platform that cannot say.
    pub place: Mutex<Option<Rect>>,
    /// The lease that was armed at each `window_place` call, in order, and none where none was: where a window stands is asked after only once the platform is armed for the lease that lent it.
    pub place_reads: Mutex<Vec<Option<String>>>,
    /// What `peek_display` says to a person who was warned: a refusal, as on a computer that lends no screen, until a test says that it lends some (`lends`).
    pub peeks: Mutex<Result<Peek, String>>,
    /// What `confirm_screen` says before it looks at what the yes is for.
    pub confirms: Mutex<Result<(), String>>,
    /// The word of the picture that the person was shown and has not said yes to or taken back: the adapter keeps one at a time.
    pub shown: Mutex<Option<String>>,
    /// The lease that was armed and not let go of: its Thread and its id.
    pub armed: Mutex<Option<(String, String)>>,
    /// The person's yes as the adapter keeps it once `confirm_screen` took it: the picture, the Thread, the lease and the agent that it is for. A lease that is armed has none until a yes is made for it.
    pub yes: Mutex<Option<(String, String, String, String)>>,
    /// What `bring_forward` says: that the app of the window came in front, until a test says that it could not.
    pub forwards: Mutex<Result<(), String>>,
    /// What `lent_app_in_front` says: that the app of the window has the keyboard, until a test says that another has it (`Some(false)`) or that the system cannot say (`None`).
    pub in_front: Mutex<Option<bool>>,
    mac: Box<dyn Fn(&Value) -> Value + Send + Sync>,
}

impl Machine {
    pub fn new() -> Machine {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let picked = Picked { window: "w1".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() };
        Machine {
            mac: Box::new(the_mac(asked.clone())),
            asked,
            log: Mutex::new(Vec::new()),
            picks: Mutex::new(Ok(picked)),
            arms: Mutex::new(Ok(())),
            standing: Mutex::new(Standing::Running),
            during_arm: Mutex::new(None),
            screens: Mutex::new(Vec::new()),
            screen_picks: Mutex::new(Err("this computer does not lend a screen".to_string())),
            screen_lost: Mutex::new(None),
            access_lost: Mutex::new(None),

            window_lost: Mutex::new(None),
            mark_left: Mutex::new(None),
            mark_left_beaten: Mutex::new(false),
            place: Mutex::new(None),
            place_reads: Mutex::new(Vec::new()),
            peeks: Mutex::new(Err("this computer does not lend a screen".to_string())),
            confirms: Mutex::new(Ok(())),
            shown: Mutex::new(None),
            armed: Mutex::new(None),
            yes: Mutex::new(None),
            forwards: Mutex::new(Ok(())),
            in_front: Mutex::new(Some(true)),
        }
    }

    /// The same over a Mac's adapter of the test's own, which keeps what it was asked in `asked`.
    pub fn over(asked: Arc<Mutex<Vec<Value>>>, mac: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Machine {
        Machine { mac: Box::new(mac), asked, ..Machine::new() }
    }

    pub fn said(&self) -> Vec<String> {
        self.log.locked().clone()
    }

    pub fn stands(&self, standing: Standing) {
        *self.standing.locked() = standing;
    }

    /// The platform lends these screens from now on, the main one first, and binds the one that is picked.
    pub fn lends(&self, screens: &[(u32, &str)]) {
        *self.screens.locked() = screens.iter().map(|(id, name)| (*id, name.to_string())).collect();
        *self.screen_picks.locked() =
            Ok(Picked { window: "d1.1".to_string(), generation: "c1.0000".to_string(), app: "Screen 1".to_string(), title: "1440 x 900 points".to_string() });
        *self.peeks.locked() = Ok(Peek { id: "p1.0000".to_string(), width: 2, height: 1, png: PEEK_PNG.to_vec() });
    }
}

impl Platform for Machine {
    fn call(&self, request: &Value) -> Value {
        self.log.locked().push(format!("call {}", request["op"].as_str().unwrap_or("?")));
        (self.mac)(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        self.log.locked().push(format!("pick {window}"));
        self.picks.locked().clone()
    }

    fn arm(&self, thread: &str, lease: &str, _picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.log.locked().push(format!("arm {thread} {lease} acts={acts} seconds={seconds}"));
        let hook = self.during_arm.locked().clone();
        if let Some(hook) = hook {
            hook();
        }
        let armed = self.arms.locked().clone();
        if armed.is_ok() {
            // A lease is armed with no yes to showing a screen, whatever there was before: the yes comes after it, from the person, for this lease. What the person was shown stays.
            *self.armed.locked() = Some((thread.to_string(), lease.to_string()));
            *self.yes.locked() = None;
        }
        armed
    }

    fn disarm(&self) {
        self.log.locked().push("disarm".to_string());
        *self.armed.locked() = None;
        *self.shown.locked() = None;
        *self.yes.locked() = None;
    }

    fn revoke(&self) {
        self.log.locked().push("revoke".to_string());
    }

    fn allow_resume(&self) {
        self.log.locked().push("allow_resume".to_string());
    }

    fn bring_forward(&self) -> Result<(), String> {
        self.log.locked().push("bring_forward".to_string());
        self.forwards.locked().clone()
    }

    fn lent_app_in_front(&self) -> Option<bool> {
        *self.in_front.locked()
    }

    fn standing(&self) -> Standing {
        *self.standing.locked()
    }

    fn displays(&self) -> Vec<(u32, String)> {
        self.screens.locked().clone()
    }

    fn pick_display(&self, display: u32) -> Result<Picked, String> {
        self.log.locked().push(format!("pick_display {display}"));
        self.screen_picks.locked().clone()
    }

    fn display_lost(&self) -> Option<String> {
        self.screen_lost.locked().clone()
    }

    fn access_lost(&self) -> Option<String> {
        self.access_lost.locked().clone()
    }

    fn window_lost(&self) -> Option<String> {
        self.window_lost.locked().clone()
    }

    fn mark_left_behind(&self) -> Option<(String, Rect)> {
        self.mark_left.locked().clone()
    }

    fn window_place(&self, _window: u32) -> Option<Rect> {
        let armed = self.armed.locked().as_ref().map(|(_, lease)| lease.clone());
        self.place_reads.locked().push(armed);
        *self.place.locked()
    }

    fn mark_left_taken(&self, lease: &str) -> bool {
        let mut left = self.mark_left.locked();
        if std::mem::take(&mut *self.mark_left_beaten.locked()) {
            *left = None;
            return false;
        }
        let is_this_lease = left.as_ref().is_some_and(|(held, _)| held.as_str() == lease);
        if is_this_lease {
            *left = None;
            self.log.locked().push(format!("mark_left_taken {lease}"));
        }
        is_this_lease
    }

    fn peek_display(&self, display: u32, warned: bool) -> Result<Peek, String> {
        self.log.locked().push(format!("peek_display {display} warned={warned}"));
        if !warned {
            return Err("the person was not told first that a screen shows everything on it".to_string());
        }
        let peek = self.peeks.locked().clone()?;
        *self.shown.locked() = Some(peek.id.clone());
        Ok(peek)
    }

    /// The yes is taken for the lease that is armed, for the Thread that it was armed for and for the picture that the person was shown, as the adapter takes it, and for none else.
    fn confirm_screen(&self, peek: &str, thread: &str, lease: &str, recipient: &str) -> Result<(), String> {
        self.log.locked().push(format!("confirm_screen {peek} {thread} {lease} {recipient}"));
        self.confirms.locked().clone()?;
        match self.armed.locked().as_ref() {
            Some((armed_thread, armed_lease)) if armed_thread == thread && armed_lease == lease => {}
            Some(_) => return Err("the yes is not for the lease that is armed".to_string()),
            None => return Err("no lease is armed".to_string()),
        }
        let mut shown = self.shown.locked();
        if shown.as_deref() != Some(peek) {
            return Err("the person was not shown that picture just now".to_string());
        }
        // One picture is one yes.
        *shown = None;
        *self.yes.locked() = Some((peek.to_string(), thread.to_string(), lease.to_string(), recipient.to_string()));
        Ok(())
    }

    fn withdraw_screen(&self) {
        self.log.locked().push("withdraw_screen".to_string());
        *self.shown.locked() = None;
        *self.yes.locked() = None;
    }
}

/// What the agent's adapter was handed by the host for a call of the tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub thread: String,
    pub lease: String,
    pub window: Option<String>,
    pub generation: String,
}

/// The agent's adapter: it keeps what it was told, and answers a call by writing the host's words into what the agent said and asking the door it was connected to, as the real one does. A call
/// that says a key of the host's is refused whole before any door is asked (`attended_agent::mcp::compose`), and the door is the one that was connected last: each yes opens an assembly of
/// its own, which connects its own.
pub struct Port {
    pub log: Mutex<Vec<String>>,
    /// What `bind` says.
    pub binds: Mutex<Result<(), String>>,
    pub handed: Mutex<Vec<Handed>>,
    door: Mutex<Option<Arc<Door>>>,
}

impl Port {
    pub fn new() -> Port {
        Port { log: Mutex::new(Vec::new()), binds: Mutex::new(Ok(())), handed: Mutex::new(Vec::new()), door: Mutex::new(None) }
    }

    pub fn said(&self) -> Vec<String> {
        self.log.locked().clone()
    }
}

impl AgentPort for Port {
    fn connect(&self, door: Arc<Door>) {
        self.log.locked().push("connect".to_string());
        *self.door.locked() = Some(door);
    }

    fn bind(&self, thread: &str, agent: &str, _initialize: &Value, a_person_is_at_it: bool) -> Result<(), String> {
        self.log.locked().push(format!("bind {thread} {agent} {}", if a_person_is_at_it { "person" } else { "bot" }));
        self.binds.locked().clone()
    }

    fn unbind(&self, thread: &str) {
        self.log.locked().push(format!("unbind {thread}"));
    }

    fn tool(&self) -> Value {
        json!({ "name": "screen_attended" })
    }

    fn call(&self, thread: &str, lease: &str, window: Option<&str>, generation: &str, arguments: &Value) -> Value {
        let handed = Handed { thread: thread.to_string(), lease: lease.to_string(), window: window.map(str::to_string), generation: generation.to_string() };
        self.handed.locked().push(handed);
        let answer = if says_a_host_key(arguments) {
            json!({ "ok": false, "reason": "a key of the host's is not the agent's to say", "evidence": { "code": "host_key" } })
        } else {
            let mut request = arguments.clone();
            request["v"] = json!(1);
            request["thread"] = json!(thread);
            request["lease"] = json!(lease);
            request["generation"] = json!(generation);
            if let Some(window) = window {
                request["window"] = json!(window);
            }
            let door = self.door.locked().clone();
            match door {
                Some(door) => door.ask(&request),
                None => json!({ "ok": false, "reason": "not connected" }),
            }
        };
        json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": answer["ok"] != true })
    }
}

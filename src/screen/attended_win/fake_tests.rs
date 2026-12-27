//! A Windows made of data, and a rig that speaks the boundary to an adapter that stands on it.
//!
//! The fake keeps a list of windows (in front-to-back order), the programs that own them, a tree for each, the monitors, and a clock that only moves when a test moves
//! it. It does what a real backend could be asked: it answers the facts, it applies one pattern call to one element, and it remembers every call, so that a test can
//! say not only what the adapter answered but what was done to the "screen". It has no method that could do anything else, because the trait has none.

use super::backend::{Backend, Do, DoError, Element, Hwnd, Monitor, Patterns, Process, ProcessFacts, Rect, Snapshot, TreeError, WindowFacts};
use super::identity::Identity;
use super::revoke::Halts;
use super::{Adapter, dispatch};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const OWN_PID: u32 = 4000;
pub(super) const WINDOW: Hwnd = 0x100;
pub(super) const OTHER: Hwnd = 0x200;
pub(super) const OWN: Hwnd = 0x400;
pub(super) const THREAD: &str = "t1";
pub(super) const LEASE: &str = "l1";

/// The place of the fixture window, and the pixels of an element in it.
pub(super) const WINDOW_AT: Rect = Rect::new(100, 100, 800, 600);
pub(super) const SAVE_AT: Rect = Rect::new(120, 140, 80, 30);
pub(super) const DELETE_AT: Rect = Rect::new(220, 140, 80, 30);
pub(super) const NAME_AT: Rect = Rect::new(120, 200, 300, 30);
pub(super) const SECRET_AT: Rect = Rect::new(120, 260, 300, 30);

pub(super) fn element(id: i32, role: &str, name: &str, automation_id: &str, rect: Rect) -> Element {
    Element {
        runtime_id: vec![42, id],
        role: role.into(),
        name: name.into(),
        automation_id: automation_id.into(),
        rect: Some(rect),
        enabled: true,
        offscreen: false,
        password: false,
        focusable: true,
        focused: false,
        pid: 2000,
        window: 0,
        native: 0,
        patterns: Patterns::default(),
        value: None,
        edit_before: None,
        cut: 0,
        children: Vec::new(),
    }
}

pub(super) fn button(id: i32, name: &str, automation_id: &str, rect: Rect) -> Element {
    Element { patterns: Patterns { invoke: true, ..Patterns::default() }, ..element(id, "Button", name, automation_id, rect) }
}

pub(super) fn edit(id: i32, name: &str, automation_id: &str, rect: Rect, value: &str) -> Element {
    Element {
        patterns: Patterns { value: true, ..Patterns::default() },
        value: Some(value.into()),
        ..element(id, "Edit", name, automation_id, rect)
    }
}

pub(super) fn window_facts(hwnd: Hwnd, pid: u32, thread: u32, class: &str, title: &str, rect: Rect) -> WindowFacts {
    WindowFacts {
        hwnd,
        pid,
        thread,
        class: class.into(),
        title: title.into(),
        root: hwnd,
        visible: true,
        minimized: false,
        cloaked: false,
        enabled: true,
        rect,
        dpi: 96,
        capture_blocked: false,
    }
}

pub(super) fn program(pid: u32, started: u64, image: &str) -> ProcessFacts {
    ProcessFacts { pid, started, image: image.into(), elevated: false, protected: false, same_user: true, same_session: true }
}

/// The tree of the fixture window: a window with a Save button, a Delete button, a Name field, a password field, and a pane of another program with a button of its
/// own. The numbers that a listing gives are 1 the window, 2 Save, 3 Name, 4 Secret, 5 Delete.
pub(super) fn notes_tree() -> Snapshot {
    let mut root = element(1, "Window", "Notes", "", WINDOW_AT);
    root.window = WINDOW;
    root.patterns = Patterns::default();
    let mut secret = edit(4, "Secret", "secret", SECRET_AT, "hunter2");
    secret.password = true;
    let mut pane = element(7, "Pane", "Web", "web", Rect::new(120, 320, 400, 200));
    pane.pid = 3000;
    let mut pay = button(8, "Pay", "pay", Rect::new(140, 340, 80, 30));
    pay.pid = 3000;
    pane.children.push(pay);
    root.children = vec![button(2, "Save", "save", SAVE_AT), edit(3, "Name", "name", NAME_AT, "draft"), secret, button(5, "Delete", "delete", DELETE_AT), pane];
    Snapshot { roots: vec![root] }
}

/// The tree of the second window: the window and a Send button.
pub(super) fn mail_tree() -> Snapshot {
    let mut root = element(1, "Window", "Mail", "", Rect::new(700, 300, 600, 500));
    root.window = OTHER;
    root.pid = 2100;
    let mut send = button(2, "Send", "send", Rect::new(720, 340, 80, 30));
    send.pid = 2100;
    root.children = vec![send];
    Snapshot { roots: vec![root] }
}

/// What a test does to the world after a tree was read: the world and the number of the read.
pub(super) type OnRead = Box<dyn FnMut(&mut Fake, usize) + Send>;
/// What a test does to the world in the instant before a call is made.
pub(super) type BeforePerform = Box<dyn FnOnce(&mut Fake) + Send>;
/// A rule that every call on an element is held to: the world as it is, the window, the element, the call; what is wrong with it, if anything.
pub(super) type Guard = fn(&Fake, Hwnd, &[i32], &Do) -> Option<String>;

pub(super) struct Fake {
    pub wired: bool,
    pub now: u64,
    /// The desktop that takes the person's input is the ordinary one.
    pub calm: bool,
    pub aware: bool,
    pub monitors: Vec<Monitor>,
    /// Front to back.
    pub windows: Vec<WindowFacts>,
    pub programs: BTreeMap<u32, Process>,
    pub trees: BTreeMap<Hwnd, Result<Snapshot, TreeError>>,
    pub front: Option<Hwnd>,
    /// Numbers that a listing of the windows says and that are no window when they are asked about.
    pub ghosts: Vec<Hwnd>,
    /// Every call that was made on an element, with the window it was made in.
    pub done: Vec<(Hwnd, Vec<i32>, Do)>,
    /// What `perform` answers instead of doing the call, once.
    pub failing: Option<DoError>,
    /// What is framed now, and every change of it.
    pub lit: Option<Rect>,
    pub lights: Vec<Option<Rect>>,
    pub reads: usize,
    /// The window of every tree that was read, in order.
    pub asked: Vec<Hwnd>,
    /// Runs after every read of a tree, with the number of reads so far, to make the world change between one look and the next.
    pub on_read: Option<OnRead>,
    /// Runs once at the start of the next call, to make the world change in the instant between the last look and the call.
    pub before_perform: Option<BeforePerform>,
    /// Asked of every call on an element, with the world as it is at that instant: what is wrong with the call, if anything.
    pub guard: Option<Guard>,
    /// What the guard found wrong, for each call that it did not accept.
    pub violations: Vec<String>,
}

impl Fake {
    pub(super) fn new() -> Fake {
        let mut programs = BTreeMap::new();
        programs.insert(2000, Process::Alive(program(2000, 5000, "notes.exe")));
        programs.insert(2100, Process::Alive(program(2100, 6000, "mail.exe")));
        programs.insert(OWN_PID, Process::Alive(program(OWN_PID, 100, "cursio.exe")));
        let mut trees = BTreeMap::new();
        trees.insert(WINDOW, Ok(notes_tree()));
        Fake {
            wired: true,
            now: 1_000,
            calm: true,
            aware: true,
            monitors: vec![Monitor { id: 1, rect: Rect::new(0, 0, 1920, 1080), dpi: 96 }],
            windows: vec![
                window_facts(WINDOW, 2000, 20, "NotesWindow", "Notes", WINDOW_AT),
                window_facts(OTHER, 2100, 21, "MailWindow", "Mail", Rect::new(700, 300, 600, 500)),
            ],
            programs,
            trees,
            front: Some(WINDOW),
            ghosts: Vec::new(),
            done: Vec::new(),
            failing: None,
            lit: None,
            lights: Vec::new(),
            reads: 0,
            asked: Vec::new(),
            on_read: None,
            before_perform: None,
            guard: None,
            violations: Vec::new(),
        }
    }

    pub(super) fn window_mut(&mut self, hwnd: Hwnd) -> &mut WindowFacts {
        self.windows.iter_mut().find(|window| window.hwnd == hwnd).expect("a window of the fixture")
    }

    pub(super) fn tree_mut(&mut self, hwnd: Hwnd) -> &mut Snapshot {
        self.trees.get_mut(&hwnd).and_then(|tree| tree.as_mut().ok()).expect("a tree of the fixture")
    }

    /// The element of the fixture window with this id (the second number of its runtime id).
    pub(super) fn element_mut(&mut self, id: i32) -> &mut Element {
        find_mut(&mut self.tree_mut(WINDOW).roots, &[42, id]).expect("an element of the fixture")
    }

    pub(super) fn program_mut(&mut self, pid: u32) -> &mut ProcessFacts {
        match self.programs.get_mut(&pid) {
            Some(Process::Alive(facts)) => facts,
            _ => panic!("a program of the fixture"),
        }
    }

    /// Puts a window in front of every other, as the person does by clicking on it: it takes the keyboard and the top of the order.
    pub(super) fn raise(&mut self, hwnd: Hwnd) {
        if let Some(at) = self.windows.iter().position(|window| window.hwnd == hwnd) {
            let window = self.windows.remove(at);
            self.windows.insert(0, window);
        }
        self.front = Some(hwnd);
    }
}

pub(super) fn find_mut<'a>(elements: &'a mut [Element], runtime_id: &[i32]) -> Option<&'a mut Element> {
    for element in elements {
        if element.runtime_id == runtime_id {
            return Some(element);
        }
        if let Some(found) = find_mut(&mut element.children, runtime_id) {
            return Some(found);
        }
    }
    None
}

impl Backend for Fake {
    fn wired(&self) -> bool {
        self.wired
    }

    fn now(&self) -> u64 {
        self.now
    }

    fn input_desktop_is_default(&self) -> bool {
        self.calm
    }

    fn own_pid(&self) -> u32 {
        OWN_PID
    }

    fn dpi_aware(&self) -> bool {
        self.aware
    }

    fn monitors(&self) -> Vec<Monitor> {
        self.monitors.clone()
    }

    fn window(&self, hwnd: Hwnd) -> Option<WindowFacts> {
        self.windows.iter().find(|window| window.hwnd == hwnd).cloned()
    }

    fn process(&self, pid: u32) -> Process {
        self.programs.get(&pid).cloned().unwrap_or(Process::Gone)
    }

    fn foreground(&self) -> Option<Hwnd> {
        self.front
    }

    fn window_at(&self, x: i32, y: i32) -> Option<Hwnd> {
        // A point that is on no monitor is no window's.
        if !self.monitors.iter().any(|monitor| monitor.rect.holds(x, y)) {
            return None;
        }
        self.windows.iter().find(|window| window.visible && !window.minimized && !window.cloaked && window.rect.holds(x, y)).map(|window| window.hwnd)
    }

    fn top_levels(&self) -> Vec<Hwnd> {
        self.windows.iter().map(|window| window.hwnd).chain(self.ghosts.iter().copied()).collect()
    }

    fn tree(&mut self, hwnd: Hwnd, _most_depth: usize, _most_elements: usize) -> Result<Snapshot, TreeError> {
        self.reads += 1;
        self.asked.push(hwnd);
        let tree = self.trees.get(&hwnd).cloned().unwrap_or(Err(TreeError::Gone));
        // What is read is what was there; what the hook changes is there for the look after it.
        if let Some(mut hook) = self.on_read.take() {
            let reads = self.reads;
            hook(self, reads);
            self.on_read = Some(hook);
        }
        tree
    }

    fn checked(&mut self, hwnd: Hwnd, target: &super::backend::Found, what: &Do, _until: u64, current: impl FnOnce(&Self, &Snapshot) -> bool) -> Result<(), DoError> {
        if let Some(hook) = self.before_perform.take() {
            hook(self);
        }
        let Some(Ok(snapshot)) = self.trees.get(&hwnd) else { return Err(DoError::Gone) };
        if !current(self, snapshot) {
            return Err(DoError::Changed);
        }
        let element = target.runtime_id.as_slice();
        // What the world is at this instant is what the call is held to, whatever the adapter believed a moment ago.
        if let Some(guard) = self.guard
            && let Some(wrong) = guard(self, hwnd, element, what)
        {
            self.violations.push(wrong);
        }
        if let Some(error) = self.failing.take() {
            return Err(error);
        }
        if self.window(hwnd).is_none() {
            return Err(DoError::Gone);
        }
        let Some(Ok(snapshot)) = self.trees.get_mut(&hwnd) else { return Err(DoError::Gone) };
        let Some(found) = find_mut(&mut snapshot.roots, element) else { return Err(DoError::Changed) };
        if let Do::Scroll(lines) = what {
            let Some(start) = found.patterns.vertical.filter(|value| value.allows(*lines)) else { return Err(DoError::Denied) };
            // Simulate a provider step. The production observation loop is exercised in outcome.
            found.patterns.vertical = start.stepped(*lines);
        }
        if let Do::SetValue(text) = what {
            found.value = Some(text.clone());
        }
        self.done.push((hwnd, element.to_vec(), what.clone()));
        Ok(())
    }

    fn highlight(&mut self, rect: Option<Rect>) {
        self.lit = rect;
        self.lights.push(rect);
    }
}

/// The name that the host holds for the fixture window.
pub(super) fn window_token() -> String {
    Identity { hwnd: WINDOW, pid: 2000, started: 5000, thread: 20 }.token()
}

pub(super) fn preview_of(lease: &str) -> Value {
    json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": lease, "window": window_token(), "scope": "window" })
}

/// The name that the host holds for the second window.
pub(super) fn mail_token() -> String {
    Identity { hwnd: OTHER, pid: 2100, started: 6000, thread: 21 }.token()
}

/// A `preview` of any lease, of any window or display, in any scope.
pub(super) fn look(lease: &str, window: &str, scope: &str) -> Value {
    json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": lease, "window": window, "scope": scope })
}

/// A `show`, an `act` or a `replay` of any lease and window, of the element that has this number.
pub(super) fn do_it(op: &str, lease: &str, window: &str, generation: &str, frame: &str, number: usize) -> Value {
    json!({
        "v": 1, "op": op, "thread": THREAD, "lease": lease, "window": window, "scope": "window",
        "generation": generation, "frame": frame, "selector": by_ref(number), "action": kind("invoke"),
    })
}

/// A request with one key set to something else.
pub(super) fn with(mut request: Value, key: &str, value: Value) -> Value {
    request[key] = value;
    request
}

/// A `show`, an `act` or a `replay` of the lease `l1` on the fixture window.
pub(super) fn work(op: &str, generation: &str, frame: &str, selector: Value, action: Value) -> Value {
    json!({
        "v": 1, "op": op, "thread": THREAD, "lease": LEASE, "window": window_token(), "scope": "window",
        "generation": generation, "frame": frame, "selector": selector, "action": action,
    })
}

/// A `resume` of the lease `l1` on the fixture window.
pub(super) fn resume_of(generation: &str) -> Value {
    json!({ "v": 1, "op": "resume", "thread": THREAD, "lease": LEASE, "window": window_token(), "scope": "window", "generation": generation })
}

pub(super) fn stop_of(lease: &str) -> Value {
    json!({ "v": 1, "op": "stop", "lease": lease })
}

pub(super) fn pause_of(lease: &str) -> Value {
    json!({ "v": 1, "op": "pause", "lease": lease })
}

pub(super) fn by_ref(number: usize) -> Value {
    json!({ "ref": number })
}

pub(super) fn kind(kind: &str) -> Value {
    json!({ "kind": kind })
}

/// The code of a refusal, or an empty word when it is no refusal.
pub(super) fn code(answer: &Value) -> String {
    if answer["ok"] == json!(true) {
        return String::new();
    }
    answer["evidence"]["code"].as_str().unwrap_or("?").to_string()
}

pub(super) fn is_ok(answer: &Value) -> bool {
    answer["ok"] == json!(true)
}

pub(super) struct Rig {
    pub adapter: Adapter<Fake>,
    /// The pauses and stops of this rig alone (a test leaks one, which is all that it costs).
    pub halts: &'static Halts,
}

impl Rig {
    pub(super) fn new() -> Rig {
        let halts: &'static Halts = Box::leak(Box::new(Halts::new()));
        Rig { adapter: Adapter::new(Fake::new(), halts), halts }
    }

    /// Makes a pause or a stop come right after the `n`th tree is read, as it does from the person's thread while a request is under way.
    pub(super) fn halt_after_read(&mut self, n: usize) {
        let halts = self.halts;
        self.fake().on_read = Some(Box::new(move |_, reads| {
            if reads == n {
                halts.ask();
            }
        }));
    }

    pub(super) fn call(&mut self, request: &Value) -> Value {
        dispatch(&mut self.adapter, request)
    }

    pub(super) fn fake(&mut self) -> &mut Fake {
        &mut self.adapter.backend
    }

    /// Looks at the fixture window with the lease `l1`, and gives the generation and the frame that the answer names.
    pub(super) fn open(&mut self) -> (String, String) {
        let answer = self.call(&preview_of(LEASE));
        assert!(is_ok(&answer), "the first look is answered: {answer}");
        Rig::tokens(&answer)
    }

    pub(super) fn tokens(answer: &Value) -> (String, String) {
        let word = |key: &str| answer["evidence"][key].as_str().unwrap_or("").to_string();
        (word("generation"), word("frame"))
    }

    /// Shows an element by its number in the tree, and says whether it was shown.
    pub(super) fn show(&mut self, generation: &str, frame: &str, number: usize, action: &str) -> Value {
        self.call(&work("show", generation, frame, by_ref(number), kind(action)))
    }

    pub(super) fn act(&mut self, generation: &str, frame: &str, number: usize, action: &str) -> Value {
        self.call(&work("act", generation, frame, by_ref(number), kind(action)))
    }
}

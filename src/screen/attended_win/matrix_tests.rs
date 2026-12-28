//! The rules of the adapter, asked of every order of events and not of one: a table of every way that the target can go wrong at every moment between the first look and
//! the call, random walks over the whole boundary in a world that changes under it, and requests made to mislead.
//!
//! What a call on the "screen" is held to is said once, in [`lawful`], and asked at the instant that the call is made, of the world as it is then. It does not ask the
//! adapter what it believed, so a look that was skipped or made too early shows up as a call in a world that was not the one that was approved. The walks are seeded: the
//! same seed makes the same walk on every machine, and a walk that fails says its seed and its last steps.

use super::backend::{Backend, Do, DoError, Element, Hwnd, Monitor, Process, ProcessFacts, Rect, TreeError, WindowFacts};
use super::fake_tests::{
    Fake, LEASE, OTHER, OWN_PID, Rig, SAVE_AT, THREAD, WINDOW, code, find_mut, is_ok, mail_token, mail_tree, preview_of, program, window_facts, window_token,
};
use super::handle;
use super::identity::Identity;
use super::ops::MOST_LEASES;
use super::revoke::{PENDING_FOR_MS, Place, State};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// A window of another program that lies over the others in some worlds, without the keyboard.
const COVER: Hwnd = 0x300;

/// The windows that a lease is made for in these tests, as the host is told their names: the handle, the program, when that program started, and the thread.
const APPROVED: [(Hwnd, u32, u64, u32); 2] = [(WINDOW, 2000, 5000, 20), (OTHER, 2100, 6000, 21)];

/// Programs of the system that guard a password or a permission, by the name of their file. A second list, kept apart from the adapter's, so that an entry that is lost
/// there is felt here.
const SURFACES: [&str; 9] = [
    "consent.exe",
    "logonui.exe",
    "winlogon.exe",
    "lsass.exe",
    "credentialuibroker.exe",
    "credwiz.exe",
    "securityhealthsystray.exe",
    "windowsdefender.exe",
    "taskmgr.exe",
];

const LEASES: [&str; 3] = ["l1", "l2", "l3"];

const OPS: [&str; 11] = ["preview", "show", "act", "replay", "resume", "pause", "stop", "click", "type", "approve", "grant"];

// ---- what a call is held to ------------------------------------------------------------------------------------------------------------

/// The element of the window's own program with this runtime id, reached without passing through an element of another program or of another window.
fn own<'a>(elements: &'a [Element], id: &[i32], pid: u32, hwnd: Hwnd) -> Option<&'a Element> {
    elements.iter().filter(|element| element.pid == pid && (element.window == 0 || element.window == hwnd)).find_map(|element| {
        if element.runtime_id == id { Some(element) } else { own(&element.children, id, pid, hwnd) }
    })
}

fn first_fault(faults: &[(bool, &str)]) -> Option<String> {
    faults.iter().find(|(wrong, _)| *wrong).map(|(_, why)| (*why).to_string())
}

/// What has to be true of the world at the instant of a call on an element, without asking how the adapter came to know it. Says what is wrong, if anything is.
fn lawful(world: &Fake, hwnd: Hwnd, element: &[i32], what: &Do) -> Option<String> {
    let Some(window) = world.window(hwnd) else { return Some("the window is not there".into()) };
    let Process::Alive(program) = world.process(window.pid) else { return Some("the program of the window is gone, or cannot be read".into()) };
    if !APPROVED.contains(&(hwnd, window.pid, program.started, window.thread)) {
        return Some(format!("{hwnd:x} is not the window that was approved: program {} started {}, thread {}", window.pid, program.started, window.thread));
    }
    let image = program.image.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    let fault = first_fault(&[
        (!window.visible, "the window is hidden"),
        (window.minimized, "the window is minimized"),
        (window.cloaked, "the window is on another desktop"),
        (!window.enabled, "a dialog holds the window"),
        (window.capture_blocked, "the window asked not to be captured"),
        (world.front != Some(hwnd), "the window is not the one in front"),
        (!world.calm, "the screen is locked"),
        (!world.aware, "places are not in real pixels"),
        (program.elevated, "the program has more rights"),
        (program.protected, "the program is protected"),
        (!program.same_user || !program.same_session, "the program is another user's"),
        (window.pid == OWN_PID || image.is_empty() || image == "cursio.exe", "the program is Cursio itself, or has no name"),
        (SURFACES.contains(&image.as_str()) || window.class.eq_ignore_ascii_case("Credential Dialog Xaml Host"), "the window guards a password or a permission"),
    ]);
    if fault.is_some() {
        return fault;
    }
    let Some(Ok(tree)) = world.trees.get(&hwnd) else { return Some("the window has no tree".into()) };
    let Some(found) = own(&tree.roots, element, window.pid, hwnd) else { return Some("the element is not one of the window's own".into()) };
    let Some(seen) = found.rect.and_then(|rect| rect.intersect(&window.rect)) else { return Some("the element is not in its window".into()) };
    let (x, y) = seen.center();
    let patterns = found.patterns;
    let can = match what {
        Do::Invoke => patterns.invoke,
        Do::Toggle => patterns.toggle,
        Do::Expand | Do::Collapse => patterns.expand,
        Do::Select => patterns.select,
        Do::Scroll(lines) => patterns.vertical.is_some_and(|position| position.allows(*lines)),
        Do::Key(_) => found.focused && found.role == "Edit",
        Do::Focus => found.focusable,
        Do::SetValue(_) => patterns.value && !patterns.read_only,
    };
    first_fault(&[
        (!found.enabled, "the element is switched off"),
        (found.offscreen, "the element is not on the screen"),
        (found.password && *what != Do::Focus, "the element is a password field"),
        (!can, "the element cannot be asked that"),
        (world.window_at(x, y) != Some(hwnd), "something else lies over the element"),
    ])
}

// ---- the world, and the ways that it goes wrong ----------------------------------------------------------------------------------------------

fn tweak(world: &mut Fake, hwnd: Hwnd, change: impl FnOnce(&mut WindowFacts)) {
    if let Some(window) = world.windows.iter_mut().find(|window| window.hwnd == hwnd) {
        change(window);
    }
}

fn program_of(world: &mut Fake, pid: u32, change: impl FnOnce(&mut ProcessFacts)) {
    if let Some(Process::Alive(facts)) = world.programs.get_mut(&pid) {
        change(facts);
    }
}

/// Changes the element of the notes window that has this number in the tree (the second number of its runtime id).
fn touch(world: &mut Fake, id: i32, change: impl FnOnce(&mut Element)) {
    if let Some(Ok(tree)) = world.trees.get_mut(&WINDOW)
        && let Some(element) = find_mut(&mut tree.roots, &[42, id])
    {
        change(element);
    }
}

fn remove_element(world: &mut Fake, id: i32) {
    if let Some(Ok(tree)) = world.trees.get_mut(&WINDOW) {
        for root in &mut tree.roots {
            root.children.retain(|child| child.runtime_id != [42, id]);
        }
    }
}

fn monitor_scale(world: &mut Fake, dpi: u32) {
    if let Some(monitor) = world.monitors.first_mut() {
        monitor.dpi = dpi;
    }
}

/// A window of another program over `place`, in front of the others in the order of the windows, though it has not the keyboard.
fn cover(world: &mut Fake, place: Rect) {
    world.programs.insert(2300, Process::Alive(program(2300, 7000, "paint.exe")));
    world.windows.retain(|window| window.hwnd != COVER);
    world.windows.insert(0, window_facts(COVER, 2300, 30, "CoverWindow", "Cover", place));
}

/// The world as it was at the start, with what was done in it kept: the person puts everything right.
fn heal(world: &mut Fake) {
    let fresh = Fake::new();
    world.calm = fresh.calm;
    world.aware = fresh.aware;
    world.monitors = fresh.monitors;
    world.windows = fresh.windows;
    world.programs = fresh.programs;
    world.trees = fresh.trees;
    world.trees.insert(OTHER, Ok(mail_tree()));
    world.front = fresh.front;
    world.ghosts = fresh.ghosts;
    world.failing = None;
}

/// The moments of a flow at which the world can go wrong, in order: before the first look, once the tree was told, once the element was shown, and in the instant after
/// the tree was read for the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Point {
    Look,
    Told,
    Shown,
    Read,
}

const POINTS: [Point; 4] = [Point::Look, Point::Told, Point::Shown, Point::Read];

/// One way for the world to go wrong.
struct Defect {
    name: &'static str,
    /// From which moment on it is a fault for the flow: from the first look, or only once the tree was told (what moves after that makes the tree untrue).
    from: Point,
    /// It is a fact about the window and its program, which is looked at again after the tree of a call was read. What the tree itself says cannot change after it was read.
    inside: bool,
    /// The codes that a refusal for it may carry.
    codes: &'static [&'static str],
    apply: fn(&mut Fake),
}

fn defect(name: &'static str, from: Point, inside: bool, codes: &'static [&'static str], apply: fn(&mut Fake)) -> Defect {
    Defect { name, from, inside, codes, apply }
}

fn defects() -> Vec<Defect> {
    use Point::{Look, Told};
    vec![
        defect("the window is minimized", Look, true, &["minimized"], |w| tweak(w, WINDOW, |window| window.minimized = true)),
        defect("the window is hidden", Look, true, &["hidden"], |w| tweak(w, WINDOW, |window| window.visible = false)),
        defect("the window is on another virtual desktop", Look, true, &["cloaked"], |w| tweak(w, WINDOW, |window| window.cloaked = true)),
        defect("the screen is locked", Look, true, &["locked"], |w| w.calm = false),
        defect("a dialog holds the window", Look, true, &["blocked"], |w| tweak(w, WINDOW, |window| window.enabled = false)),
        defect("the keyboard is in another window", Look, true, &["not_foreground"], |w| w.front = Some(OTHER)),
        defect("another window was brought to the front", Look, true, &["not_foreground"], |w| w.raise(OTHER)),
        defect("no window has the keyboard", Look, true, &["not_foreground"], |w| w.front = None),
        defect("another window lies over the button", Look, true, &["covered"], |w| cover(w, SAVE_AT)),
        defect("the window moved", Told, true, &["stale_frame"], |w| tweak(w, WINDOW, |window| window.rect.x += 10)),
        defect("the window went off every monitor", Look, true, &["off_screen"], |w| tweak(w, WINDOW, |window| window.rect = Rect::new(4000, 4000, 800, 600))),
        defect("the window is counted in another scale", Told, true, &["stale_frame"], |w| tweak(w, WINDOW, |window| window.dpi = 144)),
        defect("the monitor is in another scale", Told, true, &["stale_frame"], |w| monitor_scale(w, 144)),
        defect("a monitor was plugged in", Told, true, &["stale_frame"], |w| w.monitors.push(Monitor { id: 2, rect: Rect::new(1920, 0, 1280, 1024), dpi: 96 })),
        defect("two monitors are described over each other", Look, true, &["screen_layout"], |w| {
            w.monitors.push(Monitor { id: 2, rect: Rect::new(0, 0, 800, 600), dpi: 96 });
        }),
        defect("there is no monitor", Look, true, &["screen_layout", "off_screen"], |w| w.monitors.clear()),
        defect("the scale of the window is not told", Look, true, &["dpi_unknown"], |w| tweak(w, WINDOW, |window| window.dpi = 0)),
        defect("places are not in real pixels", Look, true, &["dpi_unaware"], |w| w.aware = false),
        defect("the program has more rights", Look, true, &["elevated"], |w| program_of(w, 2000, |facts| facts.elevated = true)),
        defect("the program is protected", Look, true, &["protected"], |w| program_of(w, 2000, |facts| facts.protected = true)),
        defect("the program is another user's", Look, true, &["other_user"], |w| program_of(w, 2000, |facts| facts.same_user = false)),
        defect("the program is of another session", Look, true, &["other_user"], |w| program_of(w, 2000, |facts| facts.same_session = false)),
        defect("the program is a prompt of the system", Look, true, &["system_surface"], |w| program_of(w, 2000, |facts| facts.image = "consent.exe".into())),
        defect("the window is a prompt for a password", Look, true, &["system_surface", "window_reused"], |w| {
            tweak(w, WINDOW, |window| window.class = "Credential Dialog Xaml Host".into());
        }),
        defect("the window asks not to be captured", Look, true, &["capture_blocked"], |w| tweak(w, WINDOW, |window| window.capture_blocked = true)),
        defect("the program is Cursio itself", Look, true, &["own_window"], |w| program_of(w, 2000, |facts| facts.image = "cursio.exe".into())),
        defect("the program was replaced by another with its number", Look, true, &["process_replaced"], |w| program_of(w, 2000, |facts| facts.started += 1)),
        defect("the handle belongs to a window of another thread", Look, true, &["window_reused"], |w| tweak(w, WINDOW, |window| window.thread += 1)),
        defect("the program ended", Look, true, &["process_gone"], |w| {
            w.programs.insert(2000, Process::Gone);
        }),
        defect("the program cannot be read", Look, true, &["inaccessible"], |w| {
            w.programs.insert(2000, Process::Denied);
        }),
        defect("the window is gone", Look, true, &["window_gone"], |w| w.windows.retain(|window| window.hwnd != WINDOW)),
        defect("Windows will not show what is in the window", Look, false, &["inaccessible"], |w| {
            w.trees.insert(WINDOW, Err(TreeError::Denied));
        }),
        defect("what is in the window cannot be found", Look, false, &["window_gone"], |w| {
            w.trees.insert(WINDOW, Err(TreeError::Gone));
        }),
        defect("what is in the window cannot be read", Look, false, &["tree_failed"], |w| {
            w.trees.insert(WINDOW, Err(TreeError::Failed("no".into())));
        }),
        defect("the button is switched off", Look, false, &["disabled_element"], |w| touch(w, 2, |button| button.enabled = false)),
        defect("the button is not on the screen", Look, false, &["offscreen_element"], |w| touch(w, 2, |button| button.offscreen = true)),
        defect("the button became a password field", Look, false, &["password"], |w| touch(w, 2, |button| button.password = true)),
        defect("the button cannot be pressed", Look, false, &["no_pattern"], |w| touch(w, 2, |button| button.patterns.invoke = false)),
        defect("the button was renamed", Told, false, &["element_changed"], |w| touch(w, 2, |button| button.name = "Save everything".into())),
        defect("the button is gone", Look, false, &["no_pattern", "element_gone"], |w| remove_element(w, 2)),
        defect("the button lies outside its window", Look, false, &["offscreen_element"], |w| touch(w, 2, |button| button.rect = Some(Rect::new(2000, 140, 80, 30)))),
        defect("the button has no place", Look, false, &["offscreen_element"], |w| touch(w, 2, |button| button.rect = None)),
    ]
}

// ---- every moment of a flow, every way to go wrong -------------------------------------------------------------------------------------

/// What a flow of the person and the agent in the notes window answered at each step, and the names that it went by.
struct Flow {
    answers: Vec<(&'static str, Value)>,
    generation: String,
    frame: String,
}

/// The world goes wrong at `now`, if that is the moment of the defect. The instant after the tree of the `act` was read is not set here, because it comes in the middle of
/// a request: `flow` arms it before the request is made.
fn go_wrong(rig: &mut Rig, wrong: Option<(&Defect, Point)>, now: Point) {
    if let Some((defect, at)) = wrong
        && at == now
    {
        (defect.apply)(rig.fake());
    }
}

/// What the person and the agent do when all goes well: look at the window, frame the Save button, and, on the yes, press it. Where the world is to go wrong, it does.
fn flow(rig: &mut Rig, wrong: Option<(&Defect, Point)>) -> Flow {
    let mut answers = Vec::new();
    go_wrong(rig, wrong, Point::Look);
    let looked = rig.call(&preview_of(LEASE));
    let (generation, frame) = if is_ok(&looked) { Rig::tokens(&looked) } else { ("g1".to_string(), "f1".to_string()) };
    answers.push(("preview", looked));
    go_wrong(rig, wrong, Point::Told);
    answers.push(("show", rig.show(&generation, &frame, 2, "invoke")));
    go_wrong(rig, wrong, Point::Shown);
    if let Some((defect, Point::Read)) = wrong {
        let (apply, mut armed) = (defect.apply, true);
        rig.fake().on_read = Some(Box::new(move |world, _| {
            if std::mem::take(&mut armed) {
                apply(world);
            }
        }));
    }
    answers.push(("act", rig.act(&generation, &frame, 2, "invoke")));
    Flow { answers, generation, frame }
}

fn guarded() -> Rig {
    let mut rig = Rig::new();
    rig.fake().guard = Some(lawful);
    rig
}

#[test]
fn the_flow_that_the_table_spoils_works_when_nothing_is_spoiled() {
    let nothing = defect("nothing", Point::Look, true, &[], |_| {});
    for point in POINTS {
        let mut rig = guarded();
        let done = flow(&mut rig, Some((&nothing, point)));
        for (op, answer) in &done.answers {
            assert!(is_ok(answer), "{op} at {point:?}: {answer}");
        }
        assert_eq!(rig.fake().done, vec![(WINDOW, vec![42, 2], Do::Invoke)], "at {point:?}");
        assert!(rig.fake().violations.is_empty(), "{:?}", rig.fake().violations);
        assert_eq!(rig.fake().lit, None);
    }
}

#[test]
fn no_way_for_the_world_to_go_wrong_at_any_moment_lets_a_call_through() {
    let table = defects();
    let mut asked = 0;
    for defect in &table {
        let moments = POINTS.into_iter().filter(|at| *at >= defect.from && (defect.inside || *at != Point::Read));
        for at in moments {
            asked += 1;
            let mut rig = guarded();
            let done = flow(&mut rig, Some((defect, at)));
            let case = format!("{} at {at:?}", defect.name);
            assert!(rig.fake().done.is_empty(), "{case}: a call was made: {:?}", done.answers);
            assert!(rig.fake().violations.is_empty(), "{case}: {:?}", rig.fake().violations);
            let Some((op, first)) = done.answers.iter().find(|(_, answer)| !is_ok(answer)) else { panic!("{case}: nothing was refused") };
            assert!(defect.codes.contains(&code(first).as_str()), "{case}: the {op} was refused as `{}`, and a refusal for it is one of {:?}", code(first), defect.codes);
            // A yes that was given in the world as it was does not come back when the world is put right: what is wanted is shown again.
            heal(rig.fake());
            let again = rig.act(&done.generation, &done.frame, 2, "invoke");
            assert!(!is_ok(&again), "{case}: after the world was put right: {again}");
            assert!(rig.fake().done.is_empty(), "{case}: a call was made after the world was put right");
        }
    }
    assert!(asked >= 100, "only {asked} moments were tried");
}

// ---- chance, and a walk ---------------------------------------------------------------------------------------------------------------------

/// A small pseudo-random generator (xorshift), so that a walk is the same on every machine and a seed that failed can be run again.
struct Dice(u64);

impl Dice {
    fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn roll(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11
    }

    /// A number from 0 to `n` less one.
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.roll() % u64::try_from(n).unwrap_or(1)).unwrap_or(0)
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// What the host was told of a lease, so that it can quote it back.
#[derive(Clone)]
struct Told {
    thread: String,
    scope: &'static str,
    window: String,
    generation: String,
    frame: String,
}

/// A yes that the person gave: what was framed for them, as the answer of the `show` and the screen said it.
struct Approval {
    lease: String,
    frame: String,
    action: Value,
    hwnd: Hwnd,
    runtime_id: Vec<i32>,
    at: u64,
}

/// What was done on the screen until now, to see what a request did.
struct Before {
    calls: usize,
    lights: usize,
    reads: usize,
}

struct Walk {
    seed: u64,
    dice: Dice,
    rig: Rig,
    step: usize,
    table: Vec<Defect>,
    told: BTreeMap<String, Told>,
    /// The leases that the person stopped or paused, whatever else the adapter did to them.
    stopped: BTreeSet<String>,
    paused: BTreeSet<String>,
    approval: Option<Approval>,
    /// A pause or a stop was asked for and none was done since.
    halted: bool,
    performed: usize,
    codes: BTreeMap<String, usize>,
    trace: VecDeque<String>,
    /// Where each lease was made for and how far its generation had got, so that neither goes back, and the leases that were seen ended.
    bound: BTreeMap<String, (Place, u64)>,
    ended: BTreeSet<String>,
}

impl Drop for Walk {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let last: Vec<String> = self.trace.iter().cloned().collect();
            eprintln!("the walk of seed {} failed at step {}; the last steps:\n{}", self.seed, self.step, last.join("\n"));
        }
    }
}

/// The lease that a `pause` or a `stop` names, as it is read by them: loosely, and none means all.
fn loosely(request: &Value) -> Option<&str> {
    request["lease"].as_str().filter(|lease| !lease.is_empty() && lease.len() <= 200 && !lease.chars().any(char::is_control))
}

/// The call that an action says is made.
fn expected(action: &Value) -> Option<Do> {
    Some(match action["kind"].as_str()? {
        "invoke" => Do::Invoke,
        "toggle" => Do::Toggle,
        "expand" => Do::Expand,
        "collapse" => Do::Collapse,
        "select" => Do::Select,
        "focus" => Do::Focus,
        "scroll" => Do::Scroll(i32::try_from(action["lines"].as_i64()?).ok()?),
        "set_value" => Do::SetValue(action["text"].as_str()?.to_string()),
        _ => return None,
    })
}

impl Walk {
    fn new(seed: u64) -> Walk {
        let mut rig = guarded();
        heal(rig.fake());
        Walk {
            seed,
            dice: Dice::new(seed),
            rig,
            step: 0,
            table: defects(),
            told: BTreeMap::new(),
            stopped: BTreeSet::new(),
            paused: BTreeSet::new(),
            approval: None,
            halted: false,
            performed: 0,
            codes: BTreeMap::new(),
            trace: VecDeque::new(),
            bound: BTreeMap::new(),
            ended: BTreeSet::new(),
        }
    }

    // What is asked.

    /// A lease that has not ended or been paused, or, when there is none, or now and then, a new one. When there is no room for a new one the person stops them all.
    fn fresh_lease(&mut self) -> String {
        let usable: Vec<&str> = LEASES
            .iter()
            .copied()
            .filter(|name| self.rig.adapter.bindings.get(*name).is_none_or(|binding| binding.state == State::Active))
            .collect();
        if !usable.is_empty() && !self.dice.chance(10) {
            return (*self.dice.pick(&usable)).to_string();
        }
        let open = self.rig.adapter.bindings.values().filter(|binding| !matches!(binding.state, State::Revoked(_))).count();
        if open + 1 >= MOST_LEASES {
            self.send(json!({ "v": 1, "op": "stop" }));
        }
        format!("x{}", self.step)
    }

    /// The lease, window and scope that a request names: what the host holds for the lease, or, now and then, something else, which must not get through.
    fn aim(&mut self) -> (String, String, &'static str) {
        let known: Vec<String> = self.told.keys().cloned().collect();
        let lease = if known.is_empty() || self.dice.chance(50) { (*self.dice.pick(&LEASES)).to_string() } else { self.dice.pick(&known).clone() };
        let right = self.dice.chance(88);
        if let Some(told) = self.told.get(&lease)
            && right
        {
            return (lease, told.window.clone(), told.scope);
        }
        let window = self.dice.pick(&[window_token(), mail_token(), "d1:1".to_string(), "d1:2".to_string(), "w1:999:1:1:1".to_string(), "?".to_string()]).clone();
        let scope = if self.dice.chance(80) { if window.starts_with('d') { "display" } else { "window" } } else { *self.dice.pick(&["window", "display"]) };
        (lease, window, scope)
    }

    fn thread(&mut self) -> &'static str {
        if self.dice.chance(94) { THREAD } else { "t2" }
    }

    fn looking(&mut self) -> Value {
        let (lease, window, scope) = self.aim();
        let thread = self.thread();
        let mut request = json!({ "v": 1, "op": "preview", "thread": thread, "lease": lease, "window": window, "scope": scope });
        if self.dice.chance(25) {
            request["generation"] = json!(self.told.get(&lease).map_or("g1", |told| told.generation.as_str()));
        }
        request
    }

    fn selector(&mut self) -> Value {
        match self.dice.below(10) {
            0..=5 => json!({ "ref": self.dice.below(8) + 1 }),
            6 => json!({ "id": *self.dice.pick(&["save", "delete", "name", "secret", "pay", "send"]) }),
            7 => json!({ "name": *self.dice.pick(&["Save", "Delete", "Name", "Secret", "Pay", "Send"]) }),
            8 => json!({ "name": "Save", "role": "button" }),
            _ => json!({}),
        }
    }

    fn action(&mut self) -> Value {
        match self.dice.below(10) {
            0..=4 => json!({ "kind": "invoke" }),
            5 => json!({ "kind": "set_value", "text": "hello" }),
            6 => json!({ "kind": "focus" }),
            _ => json!({ "kind": *self.dice.pick(&["toggle", "expand", "collapse", "select"]) }),
        }
    }

    /// A `show`, an `act` or a `replay`, with the names that the host was last told for the lease, or, now and then, other ones.
    fn working(&mut self, op: &str) -> Value {
        let (lease, window, scope) = self.aim();
        let current = self.dice.chance(88);
        let (generation, frame) = match self.told.get(&lease) {
            Some(told) if current && !told.frame.is_empty() => (told.generation.clone(), told.frame.clone()),
            _ => ("g1".to_string(), "f1".to_string()),
        };
        let (thread, selector, action) = (self.thread(), self.selector(), self.action());
        json!({
            "v": 1, "op": op, "thread": thread, "lease": lease, "window": window, "scope": scope,
            "generation": generation, "frame": frame, "selector": selector, "action": action,
        })
    }

    fn handing_back(&mut self) -> Value {
        let (lease, window, scope) = self.aim();
        let generation = self.told.get(&lease).map_or("g1".to_string(), |told| told.generation.clone());
        json!({ "v": 1, "op": "resume", "thread": THREAD, "lease": lease, "window": window, "scope": scope, "generation": generation })
    }

    fn ending(&mut self) -> Value {
        let op = if self.dice.chance(60) { "pause" } else { "stop" };
        if self.dice.chance(25) { json!({ "v": 1, "op": op }) } else { json!({ "v": 1, "op": op, "lease": *self.dice.pick(&LEASES) }) }
    }

    /// A request that is made to mislead: one of the above, with something changed.
    fn mislead(&mut self) {
        let mut request = match self.dice.below(6) {
            0 => self.looking(),
            1 => self.working("show"),
            2 => self.working("act"),
            3 => self.working("replay"),
            4 => self.handing_back(),
            _ => self.ending(),
        };
        for _ in 0..=self.dice.below(3) {
            spoil(&mut self.dice, &mut request);
        }
        self.send(request);
    }

    /// What goes well: look, frame an element, and, after a while in which the world may change, say yes.
    fn flow(&mut self) {
        if self.dice.chance(60) {
            heal(self.rig.fake());
        }
        let lease = self.fresh_lease();
        let (window, scope) = match self.told.get(&lease) {
            Some(told) => (told.window.clone(), told.scope),
            None => (if self.dice.chance(70) { window_token() } else { mail_token() }, "window"),
        };
        let looked = self.send(json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": lease, "window": window, "scope": scope }));
        if !is_ok(&looked) || scope != "window" {
            return;
        }
        let (generation, frame) = Rig::tokens(&looked);
        let (number, action) = (*self.dice.pick(&[2, 2, 2, 3, 5, 4]), self.action());
        let request = |op: &str| {
            json!({
                "v": 1, "op": op, "thread": THREAD, "lease": lease, "window": window, "scope": "window",
                "generation": generation, "frame": frame, "selector": { "ref": number }, "action": action,
            })
        };
        if !is_ok(&self.send(request("show"))) {
            return;
        }
        for _ in 0..self.dice.below(3) {
            if self.dice.chance(30) {
                self.shake();
            }
        }
        if self.dice.chance(8) {
            // The person is slow to say yes.
            self.rig.fake().now += PENDING_FOR_MS + 1;
        }
        let op = if self.dice.chance(15) { "replay" } else { "act" };
        self.send(request(op));
    }

    // What the world does.

    fn shake(&mut self) {
        match self.dice.below(14) {
            0..=7 => {
                let at = self.dice.below(self.table.len());
                (self.table[at].apply)(self.rig.fake());
            }
            8 | 12 => {
                let window = *self.dice.pick(&[WINDOW, OTHER]);
                self.rig.fake().raise(window);
            }
            9 | 13 => {
                let by = *self.dice.pick(&[10, 500, 5_000, 30_000, 61_000]);
                self.rig.fake().now += by;
            }
            10 => {
                let error = self.dice.pick(&[DoError::Changed, DoError::Denied, DoError::Gone, DoError::Failed("no".into())]).clone();
                self.rig.fake().failing = Some(error);
            }
            _ => {
                // The person said stop, and it is not done yet.
                self.rig.halts.ask();
                self.halted = true;
            }
        }
    }

    fn step(&mut self) {
        if self.dice.chance(25) {
            heal(self.rig.fake());
        }
        for _ in 0..[0, 0, 0, 0, 0, 0, 0, 1, 1, 2][self.dice.below(10)] {
            self.shake();
        }
        match self.dice.below(100) {
            0..=39 => self.flow(),
            40..=49 => {
                let request = self.looking();
                self.send(request);
            }
            50..=57 => {
                let request = self.working("show");
                self.send(request);
            }
            58..=67 => {
                let request = self.working("act");
                self.send(request);
            }
            68..=69 => {
                let request = self.working("replay");
                self.send(request);
            }
            70..=77 => {
                let request = self.handing_back();
                self.send(request);
            }
            78..=83 => {
                let request = self.ending();
                self.send(request);
            }
            _ => self.mislead(),
        }
    }

    // What is checked.

    fn send(&mut self, request: Value) -> Value {
        self.step += 1;
        let before = {
            let world = self.rig.fake();
            Before { calls: world.done.len(), lights: world.lights.len(), reads: world.reads }
        };
        let answer = self.rig.call(&request);
        if self.trace.len() >= 8 {
            self.trace.pop_front();
        }
        self.trace.push_back(format!("{}: {request} -> {answer}", self.step));
        self.judge(&request, &answer, &before);
        answer
    }

    /// Everything that has to hold of what a request did, whatever the request was.
    fn judge(&mut self, request: &Value, answer: &Value, before: &Before) {
        let ok = is_ok(answer);
        assert!(answer["ok"].is_boolean() && answer["reason"].is_string(), "an answer has one shape: {answer}");
        if !ok {
            let word = answer["evidence"]["code"].as_str().unwrap_or("");
            assert!(!word.is_empty(), "a refusal carries its code: {answer}");
            *self.codes.entry(word.to_string()).or_insert(0) += 1;
        }
        let op = request["op"].as_str().unwrap_or("");
        let ending = matches!(op, "pause" | "stop");
        let named = if ending { loosely(request) } else { request["lease"].as_str() };
        let now = self.rig.fake().now;
        let world = self.rig.fake();
        let calls = world.done.len() - before.calls;
        let reads = world.reads - before.reads;
        let framed = world.lights[before.lights..].iter().filter(|light| light.is_some()).count();
        assert!(world.violations.is_empty(), "a call was made in a world that was not the approved one: {:?}", world.violations);

        // One call on the screen for each `act` that was answered yes, and for nothing else.
        assert!(calls <= 1, "{calls} calls for one request");
        assert_eq!(calls == 1, ok && matches!(op, "act" | "replay"), "a call is made exactly when an act is answered yes: {answer}");
        if calls == 1 {
            self.performed += 1;
            self.has_yes_for(request, now);
        }
        // The person's word is not undone: an ended lease is refused everything, a paused one everything but being handed back, and none of them answers yes.
        if ok && !ending {
            let name = named.unwrap_or("");
            assert!(!self.stopped.contains(name), "a lease that was stopped answered yes to {op}: {request}");
            assert!(op == "resume" || !self.paused.contains(name), "a lease that was paused answered yes to {op}: {request}");
            if let Some(told) = self.told.get(name) {
                let (thread, window, scope) = (json!(told.thread), json!(told.window), json!(told.scope));
                assert!(request["thread"] == thread && request["window"] == window && request["scope"] == scope, "a lease was used for another: {request}");
            }
        }
        // A display is looked at and is never worked in.
        if !ending
            && let Some(told) = named.and_then(|name| self.told.get(name))
            && told.scope == "display"
        {
            assert!(reads == 0 && framed == 0 && calls == 0, "something was done for a display lease: {request} -> {answer}");
        }
        // A stop that was asked for and is not done stops what begins after it, and what was under way.
        if self.halted && matches!(op, "show" | "act" | "replay") {
            assert!(!ok && framed == 0 && calls == 0, "work went on after a stop was asked for: {request} -> {answer}");
        }
        if ending {
            assert!(ok, "a pause or a stop cannot be refused: {answer}");
            self.halted = false;
        }
        self.remember(request, answer, op, named.map(str::to_string));
        self.look_around();
    }

    /// A call was made: there has to be a yes behind it, for exactly this, given in the world that the call is made in.
    fn has_yes_for(&mut self, request: &Value, now: u64) {
        let Some(yes) = self.approval.take() else { panic!("a call was made with no yes pending: {request}") };
        let (hwnd, runtime_id, what) = self.rig.fake().done.last().cloned().expect("the call that was just counted");
        assert!(request["lease"] == json!(yes.lease) && request["frame"] == json!(yes.frame), "a call for another lease or tree than the one shown: {request}");
        assert_eq!(request["action"], yes.action, "a call was made that is not what was shown");
        assert_eq!(Some(what), expected(&yes.action), "a call that is not the action that was shown");
        assert_eq!((hwnd, runtime_id), (yes.hwnd, yes.runtime_id), "a call on another element or in another window than the one that was shown");
        assert!(now.saturating_sub(yes.at) <= PENDING_FOR_MS, "a yes of {} ms ago was used", now.saturating_sub(yes.at));
    }

    /// What the host holds after the request: the names that it was told, and the yes that was given.
    fn remember(&mut self, request: &Value, answer: &Value, op: &str, named: Option<String>) {
        let ok = is_ok(answer);
        let name = named.clone().unwrap_or_default();
        match op {
            "preview" if ok => {
                let (generation, frame) = Rig::tokens(answer);
                let scope = if request["scope"] == json!("display") { "display" } else { "window" };
                let (thread, window) = (request["thread"].as_str().unwrap_or("").to_string(), request["window"].as_str().unwrap_or("").to_string());
                let told = self.told.entry(name.clone()).or_insert(Told { thread, scope, window, generation: String::new(), frame: String::new() });
                told.generation = generation;
                told.frame = frame;
                if self.approval.as_ref().is_some_and(|yes| yes.lease == name) {
                    self.approval = None;
                }
            }
            "resume" if ok => {
                self.paused.remove(&name);
                if let Some(told) = self.told.get_mut(&name) {
                    told.generation = answer["evidence"]["generation"].as_str().unwrap_or("").to_string();
                    told.frame = String::new();
                }
            }
            "show" if ok => {
                let hwnd = self.told.get(&name).and_then(|told| Identity::parse(&told.window).ok()).map(|identity| identity.hwnd);
                let world = self.rig.fake();
                let (lit, now) = (world.lit, world.now);
                let window = hwnd.and_then(|hwnd| world.window(hwnd));
                assert!(
                    lit.is_some_and(|frame| window.as_ref().is_some_and(|window| frame.intersect(&window.rect) == Some(frame))),
                    "what was framed is not in the window that was approved: {lit:?} in {window:?}"
                );
                let Some(pending) = self.rig.adapter.shown.as_ref() else { panic!("an element was shown and nothing is pending") };
                self.approval = Some(Approval {
                    lease: pending.lease.clone(),
                    frame: pending.frame.clone(),
                    action: request["action"].clone(),
                    hwnd: hwnd.unwrap_or_default(),
                    runtime_id: pending.runtime_id.clone(),
                    at: now,
                });
            }
            "pause" | "stop" => {
                let leases: Vec<String> = self.told.keys().filter(|lease| named.as_deref().is_none_or(|only| only == lease.as_str())).cloned().collect();
                for lease in leases {
                    if op == "stop" {
                        self.stopped.insert(lease.clone());
                    }
                    self.paused.insert(lease);
                }
                if self.approval.as_ref().is_some_and(|yes| named.as_deref().is_none_or(|only| only == yes.lease)) {
                    self.approval = None;
                }
            }
            _ => {}
        }
    }

    /// What has to hold after every request: the frame on the screen is the yes that is pending, and that yes is for a lease that is active; a lease stays where it was
    /// made for, its generation does not go back, and an ended one does not come back.
    fn look_around(&mut self) {
        let adapter = &self.rig.adapter;
        // The adapter forgets the oldest of the leases that ended, when it needs the room, and never one that is open. The name of a forgotten lease is a new lease's if the
        // host makes one with it: the host mints the names, and nothing that was told for the old one is the new one's.
        let forgotten: Vec<String> = self.told.keys().filter(|name| !adapter.bindings.contains_key(*name)).cloned().collect();
        for name in forgotten {
            assert!(self.ended.contains(&name), "the lease {name} was forgotten while it was still open");
            for set in [&mut self.stopped, &mut self.paused, &mut self.ended] {
                set.remove(&name);
            }
            self.told.remove(&name);
            self.bound.remove(&name);
        }
        assert_eq!(adapter.backend.lit.is_some(), adapter.shown.is_some(), "a frame is on the screen exactly while a yes is pending");
        if let Some(pending) = &adapter.shown {
            let state = adapter.bindings.get(&pending.lease).map(|binding| binding.state);
            assert_eq!(state, Some(State::Active), "a yes is pending for a lease that is not active");
        } else {
            self.approval = None;
        }
        assert!(adapter.bindings.values().filter(|binding| !matches!(binding.state, State::Revoked(_))).count() <= MOST_LEASES, "more leases than there may be");
        for (name, binding) in &adapter.bindings {
            let kept = self.bound.entry(name.clone()).or_insert((binding.place.clone(), binding.generation));
            assert_eq!(kept.0, binding.place, "the lease {name} was moved to another place");
            assert!(binding.generation >= kept.1, "the generation of the lease {name} went back");
            kept.1 = binding.generation;
            assert!(!self.ended.contains(name) || matches!(binding.state, State::Revoked(_)), "the lease {name} came back from its end");
            if matches!(binding.state, State::Revoked(_)) {
                self.ended.insert(name.clone());
            }
        }
    }
}

/// Changes one thing of a request, as a careless host or a hostile agent might: leaves out a key, puts something odd in one, adds a key that is not of the boundary, or
/// says another operation.
fn spoil(dice: &mut Dice, request: &mut Value) {
    let Some(object) = request.as_object_mut() else { return };
    let keys: Vec<String> = object.keys().cloned().collect();
    match dice.below(5) {
        0 if !keys.is_empty() => {
            let key = dice.pick(&keys).clone();
            object.remove(&key);
        }
        1 if !keys.is_empty() => {
            let key = dice.pick(&keys).clone();
            object.insert(key, strange(dice, 0));
        }
        2 => {
            let key = (*dice.pick(&["approved", "consent", "admin", "agent", "risk", "role", "x", "", "\u{0}", "kind", "text", "ref"])).to_string();
            object.insert(key, strange(dice, 0));
        }
        3 => {
            object.insert("op".into(), json!(*dice.pick(&OPS)));
        }
        _ => {
            object.insert("scope".into(), json!(*dice.pick(&["window", "display", "screen", ""])));
        }
    }
}

/// A value that no host or agent should send, or one that is nearly right.
fn strange(dice: &mut Dice, depth: usize) -> Value {
    let words = [
        "", " ", "l1", "t1", "window", "display", "invoke", "g1", "f1", "../..", "C:\\Windows", "\u{0}", "a\nb", "\u{202e}evil", "\u{1F469}\u{200D}\u{1F4BB}", "%s%n", "{}",
        "null", "true", "w1:100:7d0:1388:14", "W1:100:7D0:1388:14", "w1:100:7d0:1388:14 ", "w1:0:0:0:0", "w1:ffffffffffffffffffff:1:1:1", "d1:1", "d1:ffffffffff",
        "g99999999999999999999", "approved", "admin",
    ];
    let numbers = [json!(0), json!(1), json!(-1), json!(2), json!(7), json!(i64::MAX), json!(i64::MIN), json!(u64::MAX), json!(1.5), json!(1e300)];
    match dice.below(if depth >= 2 { 6 } else { 9 }) {
        0 => Value::Null,
        1 => json!(dice.chance(50)),
        2 | 3 => dice.pick(&numbers).clone(),
        4 => json!(*dice.pick(&words)),
        5 => json!("x".repeat(300)),
        6 => Value::Array((0..dice.below(4)).map(|_| strange(dice, depth + 1)).collect()),
        7 => json!({ "ref": strange(dice, depth + 1), "kind": strange(dice, depth + 1) }),
        _ => json!({ "id": strange(dice, depth + 1), "name": strange(dice, depth + 1), "role": strange(dice, depth + 1) }),
    }
}

/// An object with the keys of the boundary, each there or not, each right or strange, and one of the operations that look or work.
fn jumble(dice: &mut Dice) -> Value {
    let mut object = serde_json::Map::new();
    if dice.chance(85) {
        object.insert("v".into(), if dice.chance(90) { json!(1) } else { strange(dice, 1) });
    }
    if dice.chance(90) {
        object.insert("op".into(), json!(*dice.pick(&OPS[..5])));
    }
    let right = [
        ("thread", json!("t1")),
        ("lease", json!("l1")),
        ("window", json!(window_token())),
        ("generation", json!("g1")),
        ("frame", json!("f1")),
        ("scope", json!("window")),
        ("selector", json!({ "ref": 2 })),
        ("action", json!({ "kind": "invoke" })),
    ];
    for (key, value) in right {
        if dice.chance(75) {
            object.insert(key.into(), if dice.chance(70) { value } else { strange(dice, 0) });
        }
    }
    Value::Object(object)
}

const SEEDS: u64 = 60;
const STEPS: usize = 250;

#[test]
fn a_walk_through_every_order_of_events_makes_no_call_that_was_not_approved() {
    let (mut performed, mut codes) = (0, BTreeMap::new());
    for seed in 1..=SEEDS {
        let mut walk = Walk::new(seed);
        for _ in 0..STEPS {
            walk.step();
        }
        performed += walk.performed;
        for (word, count) in &walk.codes {
            *codes.entry(word.clone()).or_insert(0) += count;
        }
    }
    // A walk that never gets anywhere says nothing: calls were made, and the ways to be refused were met.
    assert!(performed >= 200, "only {performed} calls were made in all the walks");
    let met = ["not_shown", "paused", "revoked", "halted", "stale_frame", "not_foreground", "covered", "expired", "stale_generation", "scope_mismatch", "view_only", "bad_request"];
    for word in met {
        assert!(codes.contains_key(word), "no walk was ever refused with `{word}`: {codes:?}");
    }
}

#[test]
fn what_is_sent_in_any_shape_gets_an_answer_of_one_shape_and_does_nothing_unasked() {
    let mut dice = Dice::new(7);
    let mut rig = guarded();
    heal(rig.fake());
    for _ in 0..4000 {
        let request = if dice.chance(50) { strange(&mut dice, 0) } else { jumble(&mut dice) };
        let answer = rig.call(&request);
        assert!(answer["ok"].is_boolean() && answer["reason"].is_string(), "{request} -> {answer}");
        assert!(is_ok(&answer) || answer["evidence"]["code"].as_str().is_some_and(|word| !word.is_empty()), "{request} -> {answer}");
    }
    // Nothing was shown, because nothing that was sent was a `show` that is right in all its keys; so nothing was done either.
    assert!(rig.fake().violations.is_empty(), "{:?}", rig.fake().violations);
    assert!(rig.fake().done.is_empty());
}

#[test]
fn with_no_backend_wired_everything_that_is_sent_is_refused_in_one_shape() {
    let mut dice = Dice::new(99);
    for _ in 0..3000 {
        let request = if dice.chance(50) { strange(&mut dice, 0) } else { jumble(&mut dice) };
        let answer = handle(&request);
        let word = code(&answer);
        assert!(answer["ok"] == json!(false) && answer["reason"].is_string(), "{request} -> {answer}");
        assert!(word == "unwired" || word.starts_with("bad_"), "{request} -> {answer}");
    }
}

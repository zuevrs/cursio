//! The recipe of a task, through the command's own boundary (`Relay::answer`, what the socket of `cursio screen attended` hands every call to) over the real adapter of the agent, the
//! station, the strip, the guard and the controller, and a platform that has two builds of one program on it. What an agent is given after a task, and what of it does not carry over to the
//! next build of the program: the window, the frames, the lease and the person's yes are all new, and each step is found again by what the element is. Also who may do steps that were written
//! somewhere else (a helper's text is done by the Thread the person chose, after that Thread's own look, and the helper's program reaches nothing), and what is left of the person's yes to a
//! step after they were in another Thread (nothing: the step is asked again).
//!
//! The same boundary for a picture: what an agent that asks for the picture of a frame is told today. It is a refusal in words from the first layer that has one to give (the agent's adapter
//! for an agent that takes none, the Mac's link for the rest, the lease for a display), and nothing that a careless platform put into a look (a picture, where it kept it) goes on, and no
//! call of another Thread's pane reaches the window. A picture that is given is proved one layer down, over a fake window (`attended/link/tests/recipient.rs`), because the platform here is
//! the Mac's and the Mac gives none yet.
//!
//! What this does not reach: the socket and the process of the command (`relay_system`), the Mac's own adapter and the system's input, and a real agent. The first has tests of its own;
//! the others need a window, the person's permissions and a program that is not a stand-in, which no test here has.

use super::builds::{Build, Builds, PATH, PICTURE};
use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::{PausedBy, Standing, uninstall};
use crate::screen::attended_agent::Attended;
use crate::screen::attended_host::AgentAdapter;
use crate::screen::attended_host::bridge::{Face, Runner};
use crate::screen::attended_host::station::ThreadFacts;
use crate::screen::attended_host::station::tests::{OTHER, pane_of};
use crate::screen::attended_host::tests::{THREAD, initialize, said};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use crate::unpoisoned::Locked as _;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

mod recovery_tests;
mod replace_tests;
mod verified_tests;
#[cfg(unix)]
mod socket_tests;

/// How programs came to run: a table of each program and the one that started it.
struct Tree(HashMap<u32, u32>);

impl Kin for Tree {
    fn parent(&self, pid: u32) -> Option<u32> {
        self.0.get(&pid).copied()
    }
}

/// The program of each pane, as the session says it: the shell of pane 11 is 4001, and that of pane 12 is 4002.
fn shells(pane: u32) -> Option<u32> {
    match pane {
        11 => Some(4001),
        12 => Some(4002),
        _ => None,
    }
}

/// The command of an agent in the pane of `THREAD` is 5003 and that of an agent in the pane of `OTHER` is 6003: each was started by the agent, which the shell of its pane started.
const IN_THREAD: u32 = 5003;
const IN_OTHER: u32 = 6003;

fn programs() -> Tree {
    Tree(HashMap::from([(5003, 5002), (5002, 5001), (5001, 4001), (4001, 1), (6003, 6002), (6002, 6001), (6001, 4002), (4002, 1)]))
}

/// The program as it was: its window is `w-a` and the system numbers it 7.
fn first_build() -> Build {
    Build { id: 7, window: "w-a", generation: "g-a", drawn: vec![("AXButton", "Save"), ("AXButton", "Open"), ("AXButton", "Export"), ("AXButton", "Cancel")] }
}

/// The program after a change: a window of its own, another generation, the buttons in another order (so with other numbers), one of them under another name that says what it
/// does, and two that are alike where there was one.
fn next_build() -> Build {
    Build {
        id: 9,
        window: "w-b",
        generation: "g-b",
        drawn: vec![("AXButton", "Cancel"), ("AXButton", "Export"), ("AXButton", "Open"), ("AXButton", "Open"), ("AXButton", "Save and send")],
    }
}

fn window_of(id: u32) -> ui::Scope {
    ui::Scope::Window { id, app: "Notes".to_string(), title: "Notes".to_string() }
}

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// The station over the real adapter of the agent and the two builds, with the relay in front of it. The one controller of the process is this one until it is dropped.
struct Fixture {
    station: Arc<Station>,
    relay: Arc<Relay>,
    screen: Arc<Builds>,
    strip: Arc<Own>,
    queue: Queue,
    /// The agent that the card of each Thread names as the one that gets the window: the agent that the window told the station of.
    agents: Mutex<HashMap<String, &'static str>>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        uninstall();
    }
}

fn fixture() -> Fixture {
    fixture_over(Builds::of(vec![first_build(), next_build()]))
}

fn fixture_over(builds: Builds) -> Fixture {
    let alone = ALONE.locked();
    uninstall();
    let screen = Arc::new(builds);
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let run: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    let agent = Arc::new(AgentAdapter::standing_in(Arc::new(Attended::new())));
    let station = Station::new(screen.clone(), agent, strip.clone(), run);
    let relay = Relay::new(station.clone(), Arc::new(programs()), Arc::new(Panes::new(station.clone(), Arc::new(shells))));
    Fixture { station, relay, screen, strip, queue, agents: Mutex::new(HashMap::new()), _alone: alone }
}

fn told(answer: &str) -> (Value, bool) {
    said(&serde_json::from_str(answer).expect("an answer is one JSON line"))
}

fn code(answer: &Value) -> &str {
    answer["evidence"]["code"].as_str().unwrap_or("")
}

fn preview() -> Value {
    json!({ "op": "preview" })
}

fn replay() -> Value {
    json!({ "op": "replay" })
}

/// What an agent that takes pictures says at its start.
fn takes_pictures() -> Value {
    let mut said = initialize();
    said["agentCapabilities"]["promptCapabilities"]["image"] = json!(true);
    said
}

/// The agent asks for the picture of `frame`, within a bound.
fn picture_of(frame: &Value) -> Value {
    json!({ "op": "preview", "frame": frame, "image": { "max_side": 64, "max_bytes": 1_000 } })
}

/// Nothing of the synthetic picture, or of where the careless platform said that it kept it, is in what the agent was told.
fn has_no_pixels(answer: &Value) {
    let text = answer.to_string();
    for never in [PICTURE, PATH, "image/png"] {
        assert!(!text.contains(never), "{never}: {text}");
    }
}

impl Fixture {
    /// The jobs that the station gave to the platform's side, run in the order they were given until none is left.
    fn settle(&self) {
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *self.queue.locked());
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                job();
            }
        }
    }

    /// The window says the Thread has an agent and a person at it, and that it is the one in front.
    fn thread(&self, thread: &str) {
        self.agents.locked().insert(thread.to_string(), "Claude");
        self.station.thread_began(thread, ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it: true, pane: pane_of(thread) });
    }

    /// The same, for an agent that takes pictures.
    fn thread_with_pictures(&self, thread: &str) {
        self.agents.locked().insert(thread.to_string(), "Codex");
        self.station.thread_began(thread, ThreadFacts { agent: "codex".to_string(), initialize: takes_pictures(), a_person_is_at_it: true, pane: pane_of(thread) });
    }

    /// The window says that a program which an agent started, and not a person, runs in the Thread: the helper of an agent that is in another Thread.
    fn helper(&self, thread: &str) {
        self.station.thread_began(thread, ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it: false, pane: pane_of(thread) });
    }

    /// The person chooses a window in the Thread's strip and presses Share: a look, and nothing more. The card names the agent that the window said runs in the Thread.
    fn go(&self, thread: &str, scope: ui::Scope) {
        let agent = self.agents.locked().get(thread).copied().unwrap_or("Claude").to_string();
        let request = {
            let mut strip = self.strip.0.locked();
            strip.choose(thread, ui::Recipient { agent, computer: None }, scope, ui::Asked::Person).expect("a window may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        self.station.request(request);
        self.settle();
    }

    fn press(&self, intent: ui::Intent) {
        let request = self.strip.0.locked().intend(intent).expect("the press asks");
        self.station.request(request);
        self.settle();
    }

    /// The person's yes to work the window that is shared, as the strip asks it of the controller.
    fn work(&self, scope: ui::Scope) {
        self.station.request(ui::Request::Work { scope });
        self.settle();
    }

    /// The question that stands on the strip for the person, if there is one.
    fn question(&self) -> Option<ui::Ask> {
        match self.strip.0.locked().step() {
            ui::Step::Live(live) => live.asking.clone(),
            _ => None,
        }
    }

    /// The person answers the question that stands on the strip, with a yes or a no.
    fn answers(&self, yes: bool) {
        let ask = self.question().expect("the person is asked");
        self.press(if yes { ui::Intent::Allow(ask.id) } else { ui::Intent::Refuse(ask.id) });
    }

    /// One call of the command, from the program at `peer`: the answer and whether it was an error.
    fn say(&self, peer: u32, call: Value) -> (Value, bool) {
        told(&self.relay.answer(Some(peer), &call.to_string()))
    }

    /// The agent looks, and is given the tree.
    fn look(&self, peer: u32) -> Value {
        let (looked, was_error) = self.say(peer, preview());
        assert!(!was_error, "a look was refused: {looked}");
        looked["tree"].clone()
    }

    /// The agent acts on what `selector` says in the frame that it looked at.
    fn acts(&self, peer: u32, frame: &Value, selector: Value, action: Value) -> (Value, bool) {
        self.say(peer, json!({ "op": "act", "frame": frame, "selector": selector, "action": action }))
    }

    /// The agent presses the button called `name`.
    fn presses(&self, peer: u32, frame: &Value, name: &str) -> (Value, bool) {
        self.acts(peer, frame, json!({ "role": "AXButton", "name": name }), json!({ "kind": "press" }))
    }

    /// The agent does one step of a recipe, as the recipe says it.
    fn does(&self, peer: u32, frame: &Value, step: &Value) -> (Value, bool) {
        self.acts(peer, frame, step["selector"].clone(), step["action"].clone())
    }

    /// The agent asks for the recipe of what it did.
    fn recipe(&self, peer: u32) -> Value {
        let (made, was_error) = self.say(peer, replay());
        assert!(!was_error, "the recipe was refused: {made}");
        made["evidence"]["recipe"].clone()
    }

    /// The Thread is shared the first build's window and works it: each of `names` is looked at and pressed. The frame of the last look is given back.
    fn works_the_first_build(&self, thread: &str, peer: u32, names: &[&str]) -> Value {
        self.go(thread, window_of(7));
        self.work(window_of(7));
        let mut frame = Value::Null;
        for name in names {
            frame = self.look(peer)["frame"].clone();
            let (done, was_error) = self.presses(peer, &frame, name);
            assert!(!was_error, "{name}: {done}");
        }
        frame
    }
}

/// A task in the first build with the recipe asked for at its end, then the program is built again: the window the lease is for is gone, the lease with it, and the person shares the window
/// of the next build for a look and says yes to work it when they are asked. Returns the station and the recipe, which only the agent holds now.
fn in_the_next_build() -> (Fixture, Value) {
    let fx = fixture();
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    fx.works_the_first_build(THREAD, IN_THREAD, &["Save", "Open", "Export"]);
    let recipe = fx.recipe(IN_THREAD);
    fx.screen.quits("w-a");
    let (gone, was_error) = fx.say(IN_THREAD, preview());
    assert!(was_error && code(&gone) == "window_gone", "{gone}");
    fx.settle();
    assert!(!fx.station.is_open(), "the share of the window that is gone is over");
    fx.go(THREAD, window_of(9));
    let tree = fx.look(IN_THREAD);
    let (looked_only, was_error) = fx.presses(IN_THREAD, &tree["frame"], "Export");
    assert!(was_error && code(&looked_only) == "view_only", "{looked_only}");
    fx.answers(true);
    (fx, recipe)
}

#[test]
fn the_recipe_of_a_task_is_made_by_the_command_from_what_was_done_and_asks_nothing_of_the_window() {
    let fx = fixture();
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    // Before the person's Go the command reaches nothing, and so does the ask for a recipe.
    let (before, was_error) = fx.say(IN_THREAD, replay());
    assert!(was_error && code(&before) == "not_connected", "{before}");

    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let (nothing, was_error) = fx.say(IN_THREAD, replay());
    assert!(was_error && code(&nothing) == "nothing_done", "nothing was done yet, so there is nothing to make a recipe of: {nothing}");

    for name in ["Save", "Open", "Export"] {
        let frame = fx.look(IN_THREAD)["frame"].clone();
        let (done, was_error) = fx.presses(IN_THREAD, &frame, name);
        assert!(!was_error, "{name}: {done}");
    }
    // A step that was refused is not a step: there is no such button.
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let (missing, was_error) = fx.presses(IN_THREAD, &frame, "Print");
    assert!(was_error && code(&missing) == "no_match", "{missing}");
    assert_eq!(fx.screen.pressed(), ["w-a Save", "w-a Open", "w-a Export"]);

    let asked = fx.screen.asked.locked().len();
    let (made, was_error) = fx.say(IN_THREAD, replay());
    assert!(!was_error, "{made}");
    let recipe = made["evidence"]["recipe"].clone();
    let steps = recipe["steps"].as_array().expect("the recipe has steps");
    assert_eq!(steps.len(), 3, "only what was carried out is in it: {recipe}");
    for (step, name) in steps.iter().zip(["Save", "Open", "Export"]) {
        assert_eq!(step["selector"], json!({ "role": "AXButton", "name": name }), "a step says what the element is, and holds no id and no place");
        assert_eq!(step["action"], json!({ "kind": "press" }));
    }
    assert_eq!(fx.screen.asked.locked().len(), asked, "making the recipe asked nothing of the window");
    assert_eq!(fx.screen.pressed().len(), 3, "and pressed nothing");

    // What was looked at is let go of when the recipe is made: it is run in another window, after a look at that.
    let (let_go, was_error) = fx.presses(IN_THREAD, &frame, "Save");
    assert!(was_error && code(&let_go) == "look_first", "{let_go}");
    // The agent cannot say whose recipe it asks for, or for which lease and window: the command knows.
    for key in ["thread", "lease", "window", "generation"] {
        let (too_much, was_error) = fx.say(IN_THREAD, json!({ "op": "replay", key: "x" }));
        assert!(was_error && code(&too_much) == "host_key", "{key}: {too_much}");
    }
    assert_eq!(fx.screen.pressed().len(), 3);
}

#[test]
fn nothing_of_the_first_build_carries_over_to_the_next_and_the_person_says_yes_to_it_again() {
    let fx = fixture();
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    let old_frame = fx.works_the_first_build(THREAD, IN_THREAD, &["Save", "Export"]);
    let recipe = fx.recipe(IN_THREAD);
    let in_the_first = fx.screen.pressed();

    // The program is built again: the window that the lease is for is gone, and the agent is told so; the lease and what was opened for it are over.
    fx.screen.quits("w-a");
    let (gone, was_error) = fx.say(IN_THREAD, preview());
    assert!(was_error && code(&gone) == "window_gone", "{gone}");
    fx.settle();
    assert!(!fx.station.is_open());
    for call in [preview(), replay()] {
        let (closed, was_error) = fx.say(IN_THREAD, call);
        assert!(was_error && code(&closed) == "not_connected", "{closed}");
    }

    // The person shares the window of the next build, for a look.
    fx.go(THREAD, window_of(9));
    assert_eq!(fx.screen.arms.locked().last().cloned(), Some(("w-b".to_string(), false)), "the platform was told that this is a look");
    let tree = fx.look(IN_THREAD);
    assert_eq!((tree["window"].as_str(), tree["generation"].as_str()), (Some("w-b"), Some("g-b")), "it is the window of the next build");
    assert_ne!(tree["frame"], old_frame);
    // A frame of the first build is nothing to act on in the next.
    let (old, was_error) = fx.presses(IN_THREAD, &old_frame, "Export");
    assert!(was_error && code(&old) == "look_first", "{old}");
    // A yes to look is no yes to work, and the yes of the first build was for that one: the person is asked again.
    let (looked_only, was_error) = fx.presses(IN_THREAD, &tree["frame"], "Export");
    assert!(was_error && code(&looked_only) == "view_only", "{looked_only}");
    let ask = fx.question().expect("the person is asked whether the agent may work the window");
    assert!(matches!(ask.kind, ui::AskKind::Work), "{ask:?}");
    // The recipe is not kept for the next task: the agent holds it.
    let (empty, was_error) = fx.say(IN_THREAD, replay());
    assert!(was_error && code(&empty) == "nothing_done", "{empty}");
    assert_eq!(fx.screen.pressed(), in_the_first, "nothing reached the next build");

    fx.answers(true);
    assert_eq!(fx.screen.arms.locked().last().cloned(), Some(("w-b".to_string(), true)), "the platform is told to act only after the yes");
    // The yes is a new lease, and what was looked at before it is not what it holds.
    let (blind, was_error) = fx.presses(IN_THREAD, &tree["frame"], "Export");
    assert!(was_error && code(&blind) == "stale", "{blind}");
    assert_eq!(fx.screen.pressed(), in_the_first);
    // After a look, a step of the recipe is done in the window that is there.
    let tree = fx.look(IN_THREAD);
    let (done, was_error) = fx.does(IN_THREAD, &tree["frame"], &recipe["steps"][1]);
    assert!(!was_error, "{done}");
    let pressed = fx.screen.pressed();
    assert_eq!(pressed.last().map(String::as_str), Some("w-b Export"));
}

#[test]
fn a_step_is_found_again_by_what_it_is_and_what_cannot_be_found_or_told_from_another_is_not_guessed() {
    let (fx, recipe) = in_the_next_build();
    let steps = recipe["steps"].as_array().expect("the recipe has steps").clone();
    let before = fx.screen.pressed();

    // Save: no button of the next build is called that, though one does what it did.
    let tree = fx.look(IN_THREAD);
    let (absent, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[0]);
    assert!(was_error && code(&absent) == "no_match", "{absent}");
    // Open: there are two now, and nothing says which.
    let tree = fx.look(IN_THREAD);
    let (twice, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[1]);
    assert!(was_error && code(&twice) == "ambiguous", "{twice}");
    assert_eq!(fx.screen.pressed(), before, "neither was guessed at");

    // Export: it is found where the next build draws it, and not where the first did.
    let tree = fx.look(IN_THREAD);
    let (done, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[2]);
    assert!(!was_error, "{done}");
    let pressed = fx.screen.pressed();
    assert_eq!(pressed.last().map(String::as_str), Some("w-b Export"));
    let asked = fx.screen.asked.locked().clone();
    let act = asked.iter().rev().find(|request| request["op"] == "act").expect("the platform was asked to press");
    assert_eq!(act["selector"], json!({ "ref": 3 }), "the next build's own number for the button, which the first build had as 4");
}

#[test]
fn a_step_whose_element_now_says_that_it_cannot_be_taken_back_is_asked_of_the_person_and_done_once_if_they_agree() {
    let (fx, _recipe) = in_the_next_build();
    let before = fx.screen.pressed();
    // The agent finds the step again by what it means: the button that saves is called "Save and send" now.
    let by_meaning = json!({ "role": "AXButton", "name": "Save and send" });
    let press = json!({ "kind": "press" });
    let tree = fx.look(IN_THREAD);
    let (asked, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    let ask = fx.question().expect("the person is asked");
    assert!(matches!(ask.kind, ui::AskKind::Risky(ui::Risk::Send)), "{ask:?}");
    assert_eq!(fx.screen.pressed(), before, "nothing was done before the person said yes");
    let (waiting, was_error) = fx.say(IN_THREAD, replay());
    assert!(was_error && code(&waiting) == "nothing_done", "a step that waits for the person's yes is not carried out, so it is no step: {waiting}");

    fx.answers(true);
    let (done, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
    assert!(!was_error, "{done}");
    let pressed = fx.screen.pressed();
    assert_eq!(pressed.last().map(String::as_str), Some("w-b Save and send"));
    let made = fx.recipe(IN_THREAD);
    assert_eq!(made["steps"].as_array().map(Vec::len), Some(1), "only the step that was carried out is in the recipe: {made}");
    assert_eq!(made["steps"][0]["selector"]["name"], "Save and send");

    // The yes was for that one: the same step again is asked again.
    let tree = fx.look(IN_THREAD);
    let (again, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning, press);
    assert!(was_error && code(&again) == "needs_approval", "{again}");
    assert_eq!(fx.screen.pressed().len(), before.len() + 1);
}

#[test]
fn a_no_to_a_step_that_became_risky_stands_while_the_screen_is_as_it_was_and_nothing_is_pressed() {
    let (fx, _recipe) = in_the_next_build();
    let before = fx.screen.pressed();
    let by_meaning = json!({ "role": "AXButton", "name": "Save and send" });
    let press = json!({ "kind": "press" });
    let tree = fx.look(IN_THREAD);
    let (asked, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");

    fx.answers(false);
    for _ in 0..2 {
        let tree = fx.look(IN_THREAD);
        let (no, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
        assert!(was_error && code(&no) == "denied", "{no}");
    }
    assert_eq!(fx.screen.pressed(), before);
    let (declined, was_error) = fx.say(IN_THREAD, replay());
    assert!(was_error && code(&declined) == "nothing_done", "a step that the person said no to is no step: {declined}");
}

#[test]
fn the_persons_hand_holds_the_replay_back_and_their_stop_ends_it_at_the_step_it_was_at() {
    let (fx, recipe) = in_the_next_build();
    let steps = recipe["steps"].as_array().expect("the recipe has steps").clone();
    let before = fx.screen.pressed();
    let tree = fx.look(IN_THREAD);

    // The person touches the mouse: the lease is held back, and the agent can neither look nor do the step.
    fx.screen.stands(Standing::Paused(PausedBy::Manual));
    fx.station.poll();
    let (held, was_error) = fx.say(IN_THREAD, preview());
    assert!(was_error && code(&held) == "paused", "{held}");
    let (held, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[2]);
    assert!(was_error && code(&held) == "paused", "{held}");
    assert_eq!(fx.screen.pressed(), before);

    // The hand is taken off and the person lets it go on: the screen was theirs meanwhile, so what the agent looked at before is not trusted, and it looks again.
    fx.screen.stands(Standing::Running);
    fx.press(ui::Intent::Resume);
    // Pausing forgets the pre-pause frame (`look_first` / `stale_frame`), so the agent must preview again before acting.
    let (blind, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[2]);
    assert!(was_error && code(&blind) == "look_first", "{blind}");
    assert_eq!(fx.screen.pressed(), before);
    let tree = fx.look(IN_THREAD);
    let (done, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[2]);
    assert!(!was_error, "{done}");
    let at_the_step = fx.screen.pressed();
    assert_eq!(at_the_step.len(), before.len() + 1);

    // The person's own Stop ends it: the command reaches nothing, and the recipe goes with the task.
    fx.press(ui::Intent::Stop);
    assert!(!fx.station.is_open());
    for call in [preview(), replay(), json!({ "op": "act", "frame": tree["frame"], "selector": steps[2]["selector"], "action": steps[2]["action"] })] {
        let (after, was_error) = fx.say(IN_THREAD, call);
        assert!(was_error && code(&after) == "not_connected", "{after}");
    }
    assert_eq!(fx.screen.pressed(), at_the_step, "no step was taken after the stop");
}

#[test]
fn a_yes_to_a_step_that_became_risky_does_not_outlast_the_persons_visit_to_another_thread_and_the_step_is_asked_again() {
    let (fx, _recipe) = in_the_next_build();
    let before = fx.screen.pressed();
    let by_meaning = json!({ "role": "AXButton", "name": "Save and send" });
    let press = json!({ "kind": "press" });
    let tree = fx.look(IN_THREAD);
    let (asked, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    fx.answers(true);

    // The person goes to another Thread before the agent does the step: the lease waits for them there, and the yes that was given for the screen as it was is not kept for when they are back.
    fx.station.select(Some(OTHER));
    fx.settle();
    let (away, was_error) = fx.say(IN_THREAD, preview());
    assert!(was_error && code(&away) == "paused", "{away}");
    let (held, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
    assert!(was_error && code(&held) == "paused", "{held}");
    assert_eq!(fx.screen.pressed(), before, "nothing was done while the person was elsewhere");

    fx.station.select(Some(THREAD));
    fx.settle();
    fx.press(ui::Intent::Resume);
    let tree = fx.look(IN_THREAD);
    let (again, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
    assert!(was_error && code(&again) == "needs_approval", "the person is asked again: {again}");
    assert!(matches!(fx.question().map(|ask| ask.kind), Some(ui::AskKind::Risky(ui::Risk::Send))), "{:?}", fx.question());
    assert_eq!(fx.screen.pressed(), before, "nothing was done on the yes of before");

    // The new yes is for what they see now, and doing the step uses it up.
    fx.answers(true);
    let (done, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning.clone(), press.clone());
    assert!(!was_error, "{done}");
    let pressed = fx.screen.pressed();
    assert_eq!(pressed.len(), before.len() + 1);
    assert_eq!(pressed.last().map(String::as_str), Some("w-b Save and send"));
    let tree = fx.look(IN_THREAD);
    let (once, was_error) = fx.acts(IN_THREAD, &tree["frame"], by_meaning, press);
    assert!(was_error && code(&once) == "needs_approval", "{once}");
    assert_eq!(fx.screen.pressed().len(), before.len() + 1);
}

#[test]
fn the_recipe_is_of_the_thread_that_did_the_steps_and_of_the_attempt_that_was_not_cancelled() {
    let fx = fixture();
    fx.thread(THREAD);
    fx.thread(OTHER);
    fx.station.select(Some(THREAD));

    // A first attempt of the Thread does one step and the person cancels it: what it did is not asked for afterwards.
    fx.works_the_first_build(THREAD, IN_THREAD, &["Save"]);
    fx.press(ui::Intent::Stop);
    assert!(!fx.station.is_open());
    let (cancelled, was_error) = fx.say(IN_THREAD, replay());
    assert!(was_error && code(&cancelled) == "not_connected", "{cancelled}");

    // The retry is a task of its own, and its recipe holds what it did.
    fx.works_the_first_build(THREAD, IN_THREAD, &["Export"]);
    let recipe = fx.recipe(IN_THREAD);
    assert_eq!(recipe["steps"].as_array().map(Vec::len), Some(1), "nothing of the cancelled attempt is in it: {recipe}");
    assert_eq!(recipe["steps"][0]["selector"]["name"], "Export");
    // The program of another pane is not this Thread's, and what a call names is no Thread.
    let (other, was_error) = fx.say(IN_OTHER, replay());
    assert!(was_error && code(&other) == "not_connected", "{other}");
    let (named, was_error) = fx.say(IN_THREAD, json!({ "op": "replay", "thread": OTHER }));
    assert!(was_error && code(&named) == "host_key", "{named}");

    // The other Thread's own task makes its own recipe, which the first Thread's pane cannot ask for.
    fx.press(ui::Intent::Stop);
    fx.station.select(Some(OTHER));
    fx.settle();
    fx.works_the_first_build(OTHER, IN_OTHER, &["Open"]);
    let others = fx.recipe(IN_OTHER);
    assert_eq!(others["steps"].as_array().map(Vec::len), Some(1), "{others}");
    assert_eq!(others["steps"][0]["selector"]["name"], "Open");
    let (not_theirs, was_error) = fx.say(IN_THREAD, replay());
    assert!(was_error && code(&not_theirs) == "not_connected", "{not_theirs}");
    assert_eq!(fx.screen.pressed(), ["w-a Save", "w-a Export", "w-a Open"]);
}

#[test]
fn a_recipe_that_a_helper_wrote_is_done_by_the_thread_the_person_chose_after_its_own_look_and_the_helper_reaches_nothing() {
    let fx = fixture();
    fx.thread(THREAD);
    fx.helper(OTHER);
    fx.station.select(Some(THREAD));
    // What the helper wrote is text: what each element is called and what is done to it. It looked at no window of the person's, and it holds no lease.
    let written = [
        json!({ "selector": { "role": "AXButton", "name": "Export" }, "action": { "kind": "press" } }),
        json!({ "selector": { "role": "AXButton", "name": "Save" }, "action": { "kind": "press" } }),
    ];
    for peer in [IN_THREAD, IN_OTHER] {
        let (shut, was_error) = fx.say(peer, preview());
        assert!(was_error && code(&shut) == "not_connected", "nothing is shared yet, with either: {shut}");
    }

    // The person shares the window with the Thread they chose and lets its agent work it.
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let asked = fx.screen.asked.locked().len();
    // The helper's program is nobody's here: it cannot look, cannot do a step that it wrote and cannot ask for the recipe of what the chosen Thread did.
    for call in [preview(), replay(), json!({ "op": "act", "frame": frame, "selector": written[0]["selector"], "action": written[0]["action"] })] {
        let (refused, was_error) = fx.say(IN_OTHER, call);
        assert!(was_error && code(&refused) == "not_connected", "{refused}");
    }
    assert_eq!(fx.screen.asked.locked().len(), asked, "nothing of the helper reached the window");
    assert!(fx.screen.pressed().is_empty());

    // The agent of the chosen Thread is given the steps in its own words, and does each through its own tool, after a look of its own at the window that is there.
    for step in &written {
        let frame = fx.look(IN_THREAD)["frame"].clone();
        let (done, was_error) = fx.does(IN_THREAD, &frame, step);
        assert!(!was_error, "{done}");
    }
    assert_eq!(fx.screen.pressed(), ["w-a Export", "w-a Save"]);
    // A step that carries a lease, a Thread, a window or a generation of the helper's wording is refused before anything of it is read: those are the host's to say.
    let frame = fx.look(IN_THREAD)["frame"].clone();
    for key in ["thread", "lease", "window", "generation"] {
        let (too_much, was_error) = fx.say(IN_THREAD, json!({ "op": "act", "frame": frame, "selector": written[0]["selector"], "action": written[0]["action"], key: "x" }));
        assert!(was_error && code(&too_much) == "host_key", "{key}: {too_much}");
    }
    // Nor can it say that the person allowed the step, or that it comes from somewhere that is to be trusted.
    for claim in ["approved", "consent", "origin", "bot", "trusted"] {
        let (said, was_error) = fx.say(IN_THREAD, json!({ "op": "act", "frame": frame, "selector": written[0]["selector"], "action": written[0]["action"], claim: true }));
        assert!(was_error && code(&said) == "unknown_key", "{claim}: {said}");
    }
    assert_eq!(fx.screen.pressed().len(), 2);

    // What was done is the chosen Thread's own recipe, which the helper cannot ask for.
    let recipe = fx.recipe(IN_THREAD);
    assert_eq!(recipe["steps"].as_array().map(Vec::len), Some(2), "{recipe}");
    let (not_theirs, was_error) = fx.say(IN_OTHER, replay());
    assert!(was_error && code(&not_theirs) == "not_connected", "{not_theirs}");

    // The person's Stop ends the task. The same text is done again only after a new share, a new look and the person's yes to work, whoever holds it.
    fx.press(ui::Intent::Stop);
    let (over, was_error) = fx.does(IN_THREAD, &frame, &written[0]);
    assert!(was_error && code(&over) == "not_connected", "{over}");
    fx.go(THREAD, window_of(7));
    let tree = fx.look(IN_THREAD);
    let (looked_only, was_error) = fx.does(IN_THREAD, &tree["frame"], &written[0]);
    assert!(was_error && code(&looked_only) == "view_only", "{looked_only}");
    assert_eq!(fx.screen.pressed().len(), 2, "nothing more was done");
}

#[test]
fn a_picture_asked_for_through_the_command_is_refused_in_words_and_nothing_a_careless_platform_made_reaches_the_agent() {
    let fx = fixture_over(Builds::of(vec![first_build(), next_build()]).careless());
    fx.thread_with_pictures(THREAD);
    fx.station.select(Some(THREAD));
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    // Before the agent has looked there is no frame that it could ask the picture of.
    let (early, was_error) = fx.say(IN_THREAD, picture_of(&json!("f1.0")));
    assert!(was_error && code(&early) == "look_first", "{early}");

    // A look is the tree: the picture that the platform put into it, and the file it kept it in, are not given, and no word is said of a picture that was not asked for.
    let (looked, was_error) = fx.say(IN_THREAD, preview());
    assert!(!was_error, "{looked}");
    has_no_pixels(&looked);
    assert!(looked["evidence"].as_object().is_none_or(|evidence| evidence.keys().all(|key| !key.starts_with("image"))), "{looked}");
    let frame = looked["tree"]["frame"].clone();

    // The picture of that frame, within a bound, and again. MENDED to the new fact: the host seats the agent of the Thread at the Mac's link with the pick, so the Mac is asked for the picture each
    // time, within the bound that the agent named (before the seat, none was asked of the Mac at all). This platform does not say that nothing protected was in view, so what it made is refused in
    // words as often as it is asked, and none of it, nor where it kept it, is given on.
    let asked = fx.screen.asked.locked().len();
    for _ in 0..5 {
        let (said, was_error) = fx.say(IN_THREAD, picture_of(&frame));
        assert!(was_error && code(&said) == "failed", "{said}");
        assert!(said["reason"].as_str().is_some_and(|words| words.contains("picture")), "{said}");
        assert!(said.get("tree").is_none(), "{said}");
        has_no_pixels(&said);
    }
    let all = fx.screen.asked.locked().clone();
    assert!(all[..asked].iter().all(|request| request.get("image").is_none()), "a look asks for no picture");
    let pictured = &all[asked..];
    assert!(
        pictured.len() == 5 && pictured.iter().all(|request| request["image"]["max_side"] == 64 && request["image"]["max_bytes"] == 1_000),
        "the Mac was asked for the picture each time, within the bound that the agent named: {pictured:?}"
    );

    // What was refused gave nothing: the screen is looked at as before, and it is the same frame.
    let (again, was_error) = fx.say(IN_THREAD, preview());
    assert!(!was_error, "{again}");
    assert_eq!(again["tree"]["frame"], frame);
    has_no_pixels(&again);
}

#[test]
fn an_agent_that_takes_no_pictures_is_told_what_it_lacks_and_the_platform_is_asked_nothing() {
    let fx = fixture_over(Builds::of(vec![first_build(), next_build()]).careless());
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let asked = fx.screen.asked.locked().len();
    for _ in 0..3 {
        let (said, was_error) = fx.say(IN_THREAD, picture_of(&frame));
        assert!(was_error && code(&said) == "no_images", "{said}");
        assert_eq!(said["evidence"]["missing"], json!(["images"]), "{said}");
        has_no_pixels(&said);
    }
    assert_eq!(fx.screen.asked.locked().len(), asked, "the platform was asked nothing");
}

#[test]
fn a_picture_is_asked_for_only_by_the_agent_of_the_thread_that_the_window_was_shared_with() {
    let fx = fixture();
    fx.thread_with_pictures(THREAD);
    fx.thread_with_pictures(OTHER);
    fx.station.select(Some(THREAD));
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let ask = picture_of(&frame);
    let asked = fx.screen.asked.locked().len();
    // The agent of another pane is not the one that the person shared with, and a connection that the system names nobody for is nobody's: the call is refused before its words are read.
    let (other, was_error) = fx.say(IN_OTHER, ask.clone());
    assert!(was_error && code(&other) == "not_connected", "{other}");
    let (nobody, was_error) = told(&fx.relay.answer(None, &ask.to_string()));
    assert!(was_error && code(&nobody) == "not_connected", "{nobody}");
    // What the call says of the Thread, the lease, the window or the generation is not the agent's to say, even from the right pane.
    for key in ["thread", "lease", "window", "generation"] {
        let mut named = ask.clone();
        named[key] = json!("x");
        let (too_much, was_error) = fx.say(IN_THREAD, named);
        assert!(was_error && code(&too_much) == "host_key", "{key}: {too_much}");
    }
    assert_eq!(fx.screen.asked.locked().len(), asked, "nothing was asked of the window");
    // When the share is over there is no recipient left to answer.
    fx.press(ui::Intent::Stop);
    let (over, was_error) = fx.say(IN_THREAD, ask);
    assert!(was_error && matches!(code(&over), "not_connected" | "revoked"), "{over}");
    assert!(fx.screen.asked.locked().iter().all(|request| request.get("image").is_none()), "no picture was asked of the window, before the share was over or after");
}

#[test]
fn the_picture_of_a_frame_of_the_first_build_is_not_asked_of_the_next_and_none_is_asked_of_a_window_that_is_gone() {
    let fx = fixture();
    fx.thread_with_pictures(THREAD);
    fx.station.select(Some(THREAD));
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let old = fx.look(IN_THREAD)["frame"].clone();
    // The program is built again: the window that the lease is for is gone, and the share with it.
    fx.screen.quits("w-a");
    let (gone, was_error) = fx.say(IN_THREAD, preview());
    assert!(was_error && code(&gone) == "window_gone", "{gone}");
    fx.settle();
    assert!(!fx.station.is_open());
    let (closed, was_error) = fx.say(IN_THREAD, picture_of(&old));
    assert!(was_error && code(&closed) == "not_connected", "{closed}");
    // The person shares the next build: the agent of the Thread is bound anew, and the frame of the build before it is one that it was never given.
    fx.go(THREAD, window_of(9));
    let asked = fx.screen.asked.locked().len();
    let (stale, was_error) = fx.say(IN_THREAD, picture_of(&old));
    assert!(was_error && matches!(code(&stale), "look_first" | "stale"), "{stale}");
    assert_eq!(fx.screen.asked.locked().len(), asked, "nothing was asked of the next build for the picture of the first");
    // The next build's own frame is another one, and the Mac gives no picture of it yet.
    let frame = fx.look(IN_THREAD)["frame"].clone();
    assert_ne!(frame, old);
    let (said, was_error) = fx.say(IN_THREAD, picture_of(&frame));
    assert!(was_error && code(&said) == "failed", "{said}");
}

#[test]
fn a_whole_display_is_not_shared_and_so_nothing_of_it_is_looked_at_pictured_or_worked_through_the_command() {
    let fx = fixture_over(Builds::of(vec![first_build(), next_build()]).careless());
    fx.thread_with_pictures(THREAD);
    fx.station.select(Some(THREAD));
    // The person chooses a monitor and presses Share: it is told in words that no display is lent, and nothing is armed for it.
    fx.go(THREAD, ui::Scope::Display { id: 1, name: "Built-in".to_string() });
    let refused = matches!(fx.strip.0.locked().step(), ui::Step::Ended(ended) if matches!(ended.why, ui::EndWhy::Refused(_)));
    assert!(refused, "the strip says in words that the display was not shared");
    assert!(fx.screen.arms.locked().is_empty(), "nothing was armed for a display");
    let asked = fx.screen.asked.locked().len();
    for call in [
        json!({ "op": "preview", "scope": "display" }),
        json!({ "op": "preview", "scope": "display", "frame": "f1.0", "image": { "max_side": 64, "max_bytes": 1_000 } }),
        json!({ "op": "show", "scope": "display", "frame": "f1.0", "selector": { "name": "Save" } }),
        json!({ "op": "act", "scope": "display", "frame": "f1.0", "selector": { "name": "Save" }, "action": { "kind": "press" } }),
    ] {
        let (said, was_error) = fx.say(IN_THREAD, call.clone());
        assert!(was_error, "{call}: {said}");
        assert!(said.get("tree").is_none(), "{call}: {said}");
        has_no_pixels(&said);
    }
    assert_eq!(fx.screen.asked.locked().len(), asked, "the platform was asked nothing: no display was looked at, and none was captured");
    assert!(fx.screen.pressed().is_empty());
}

#[test]
fn a_window_that_is_shared_is_not_a_display_and_the_display_is_not_in_its_lease() {
    let fx = fixture();
    fx.thread_with_pictures(THREAD);
    fx.station.select(Some(THREAD));
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let asked = fx.screen.asked.locked().len();
    for call in [
        json!({ "op": "preview", "scope": "display" }),
        json!({ "op": "preview", "scope": "display", "frame": frame, "image": { "max_side": 64, "max_bytes": 1_000 } }),
        json!({ "op": "show", "scope": "display", "frame": frame, "selector": { "name": "Save" } }),
        json!({ "op": "act", "scope": "display", "frame": frame, "selector": { "role": "AXButton", "name": "Save" }, "action": { "kind": "press" } }),
    ] {
        let (said, was_error) = fx.say(IN_THREAD, call.clone());
        assert!(was_error && code(&said) == "scope", "{call}: {said}");
    }
    assert_eq!(fx.screen.asked.locked().len(), asked, "nothing was asked of the platform");
    assert!(fx.screen.pressed().is_empty());
}

#[test]
fn returning_before_the_hold_runs_does_not_restore_the_frame() {
    let fx = fixture();
    fx.thread(THREAD);
    fx.thread(OTHER);
    fx.station.select(Some(THREAD));
    fx.works_the_first_build(THREAD, IN_THREAD, &["Save"]);
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let before = fx.screen.pressed();
    let arms = fx.screen.arms.locked().len();
    assert!(fx.presses(IN_OTHER, &frame, "Open").1);
    fx.station.select(Some(OTHER));
    fx.station.select(Some(THREAD));
    assert!(fx.presses(IN_THREAD, &frame, "Open").1);
    fx.settle();
    fx.press(ui::Intent::Resume);
    assert!(fx.presses(IN_THREAD, &frame, "Open").1);
    assert_eq!(fx.screen.pressed(), before);

    let fresh = fx.look(IN_THREAD)["frame"].clone();
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    assert!(!fx.presses(IN_THREAD, &fresh, "Open").1);
    assert_eq!(fx.screen.pressed().len(), before.len() + 1);
    assert_eq!(fx.screen.arms.locked().len(), arms);
}

#[test]
fn view_only_names_the_resolved_step_and_control_does_not_send_it() {
    let fx = fixture();
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    fx.go(THREAD, window_of(7));
    let tree = fx.look(IN_THREAD);
    let (reply, failed) = fx.presses(IN_THREAD, &tree["frame"], "Export");
    assert!(failed && code(&reply) == "view_only");
    let ask = fx.question().unwrap();
    assert_eq!(ask.kind, ui::AskKind::Work);
    assert_eq!((ask.target.action.as_str(), ask.target.label.as_str()), ("press", "Export"));
    fx.answers(true);
    assert!(fx.screen.pressed().is_empty());
    assert!(fx.screen.arms.locked().last().unwrap().1);
}

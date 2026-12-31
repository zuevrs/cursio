//! A pause that the person presses while a yes is being made: the strip shows it at once, and the lease that the yes makes is held back for it,
//! wherever in the making the press reached the controller.

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::{Machine, Port};
use crate::screen::attended::{Adapter, AgentPort, Consent, Event, Pause, Picked, Platform, Response, Standing, uninstall};
use crate::screen::attended_ui::Controller as _;
use serde_json::{Value, json};
use std::sync::MutexGuard;

const THREAD: &str = "thread-1";

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// Runs what was kept, and what that keeps in its turn.
fn run_all(queue: &Queue) {
    loop {
        let jobs: Vec<_> = std::mem::take(&mut *queue.locked());
        if jobs.is_empty() {
            return;
        }
        for job in jobs {
            job();
        }
    }
}

/// The platform, with something that happens once a window is picked and before the lease is made.
struct Hooked {
    machine: Arc<Machine>,
    after_pick: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl Platform for Hooked {
    fn call(&self, request: &Value) -> Value {
        self.machine.call(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let picked = self.machine.pick(window);
        let hook = self.after_pick.locked().clone();
        if let Some(hook) = hook {
            hook();
        }
        picked
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.machine.arm(thread, lease, picked, acts, seconds)
    }

    fn disarm(&self) {
        self.machine.disarm()
    }

    fn revoke(&self) {
        self.machine.revoke()
    }

    fn allow_resume(&self) {
        self.machine.allow_resume()
    }

    fn standing(&self) -> Standing {
        self.machine.standing()
    }
}

struct Scene {
    live: Arc<Live>,
    strip: Arc<Own>,
    bridge: Arc<Bridge>,
    machine: Arc<Machine>,
    hooked: Arc<Hooked>,
    queue: Queue,
    told: Arc<Mutex<Vec<Event>>>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        uninstall();
    }
}

/// An assembly over a stand-in platform, and a strip of its own that the person presses: what waits on the platform is kept until the test runs it, as when the platform is slow.
fn scene() -> Scene {
    let alone = ALONE.locked();
    uninstall();
    let machine = Arc::new(Machine::new());
    let hooked = Arc::new(Hooked { machine: machine.clone(), after_pick: Mutex::new(None) });
    let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let agent: Arc<dyn AgentPort> = Arc::new(Port::new());
    let live = Live::open(Consent::when(true), Some(policy), hooked.clone(), agent).expect("it opens");
    live.thread_began(THREAD, "claude", &json!({}), true).expect("the Thread is bound");
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let run: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(live.clone(), strip.clone(), run);
    let told = Arc::new(Mutex::new(Vec::new()));
    let into = told.clone();
    live.controller().subscribe(move |event| into.locked().push(event.clone()));
    Scene { live, strip, bridge, machine, hooked, queue, told, _alone: alone }
}

fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

impl Scene {
    /// The person shows the window for a look, and the yes is made.
    fn look(&self) {
        let asked = {
            let mut strip = self.strip.0.locked();
            let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
            strip.choose(THREAD, recipient, window(), ui::Asked::Person).expect("a window may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        self.bridge.request(asked);
        run_all(&self.queue);
    }

    /// The person lets it work: the yes is asked, and waits on the platform.
    fn lets_it_work(&self) {
        self.bridge.request(ui::Request::Work { scope: window() });
    }

    /// One press on the strip, as the strip makes it a request.
    fn press(&self, intent: ui::Intent) -> bool {
        let asked = self.strip.0.locked().intend(intent);
        let offered = asked.is_some();
        if let Some(asked) = asked {
            self.bridge.request(asked);
        }
        offered
    }

    fn held(&self) -> Option<Pause> {
        self.live.controller().state(THREAD).lent.and_then(|lent| lent.held)
    }

    fn shown(&self) -> Option<ui::PauseWhy> {
        self.strip.0.locked().live().and_then(|live| live.paused)
    }

    /// What the controller told, in order, by the kind of each.
    fn kinds(&self) -> Vec<String> {
        self.told.locked().iter().map(|event| format!("{event:?}").split([' ', '{']).next().unwrap_or("").to_string()).collect()
    }

    /// Whether the platform was told to hold after it was armed for the last time.
    fn platform_holds_what_it_armed(&self) -> bool {
        let said = self.machine.said();
        let armed = said.iter().rposition(|line| line.starts_with("arm ")).expect("the platform was armed");
        said[armed..].iter().any(|line| line == "call pause")
    }
}

/// Where in the making of the yes the person's press of Pause reaches the controller.
#[derive(Clone, Copy, Debug)]
enum Moment {
    /// Before the window is picked: the old lease is held back, and then the yes takes its place.
    BeforeThePick,
    /// After the window is picked and before the lease is made.
    BetweenThePickAndTheLease,
}

/// The person lets it work and presses Pause while the yes is being made, and what the platform was waited for is done at `moment`.
fn pauses_during_the_yes(scene: &Scene, moment: Moment) {
    scene.look();
    scene.lets_it_work();
    match moment {
        Moment::BeforeThePick => {
            assert!(scene.press(ui::Intent::Pause), "the strip offers a pause");
            // The press is told to the controller before the yes is made: the jobs run in the other order.
            scene.queue.locked().reverse();
        }
        Moment::BetweenThePickAndTheLease => {
            let (bridge, strip, queue) = (Arc::downgrade(&scene.bridge), Arc::downgrade(&scene.strip), scene.queue.clone());
            *scene.hooked.after_pick.locked() = Some(Arc::new(move || {
                let (Some(bridge), Some(strip)) = (bridge.upgrade(), strip.upgrade()) else { return };
                let asked = strip.0.locked().intend(ui::Intent::Pause);
                if let Some(asked) = asked {
                    bridge.request(asked);
                }
                run_all(&queue);
            }));
        }
    }
    run_all(&scene.queue);
    *scene.hooked.after_pick.locked() = None;
}

/// The lease that the yes made is held back, the strip, the controller and the platform say so, and one go on of the person lets it go.
fn is_kept_through(moment: Moment) {
    let scene = scene();
    pauses_during_the_yes(&scene, moment);

    assert_eq!(scene.held(), Some(Pause::Person), "{moment:?}: the lease that the yes made is held back");
    assert_eq!(scene.shown(), Some(ui::PauseWhy::Person), "{moment:?}: the strip says what the controller says");
    assert_eq!(scene.kinds(), ["Lent", "Held", "Ended", "Lent", "Held"], "{moment:?}: the strip is told of the new lease, and then of its being held back");
    assert!(scene.platform_holds_what_it_armed(), "{moment:?}: the platform is told too: {:?}", scene.machine.said());
    assert!(!scene.press(ui::Intent::Pause), "{moment:?}: a pause that stands is not pressed again");

    // Only the person's go on lets it go, once, through the platform first.
    assert!(scene.press(ui::Intent::Resume), "{moment:?}: the strip offers a go on");
    run_all(&scene.queue);
    assert_eq!((scene.held(), scene.shown()), (None, None), "{moment:?}: one go on lets it go");
    assert!(scene.machine.said().iter().any(|line| line == "allow_resume"), "{moment:?}: {:?}", scene.machine.said());
    assert_eq!(scene.kinds().last().map(String::as_str), Some("Resumed"), "{moment:?}");
}

#[test]
fn a_pause_that_reached_the_controller_before_the_window_was_picked_is_kept_by_the_lease_the_yes_makes() {
    is_kept_through(Moment::BeforeThePick);
}

#[test]
fn a_pause_that_reached_the_controller_between_the_pick_and_the_lease_is_kept_by_the_lease_the_yes_makes() {
    is_kept_through(Moment::BetweenThePickAndTheLease);
}

#[test]
fn a_pause_that_reached_the_controller_after_the_yes_was_made_is_held_once() {
    let scene = scene();
    scene.look();
    scene.lets_it_work();
    assert!(scene.press(ui::Intent::Pause));
    run_all(&scene.queue);

    assert_eq!((scene.held(), scene.shown()), (Some(Pause::Person), Some(ui::PauseWhy::Person)));
    assert_eq!(scene.kinds(), ["Lent", "Ended", "Lent", "Held"], "the lease is held back once, however many times it was asked to be");
    assert!(scene.platform_holds_what_it_armed(), "{:?}", scene.machine.said());
}

#[test]
fn a_yes_that_was_made_with_no_pause_on_the_strip_is_not_held_back() {
    let scene = scene();
    scene.look();
    scene.lets_it_work();
    run_all(&scene.queue);

    assert_eq!((scene.held(), scene.shown()), (None, None));
    assert_eq!(scene.kinds(), ["Lent", "Ended", "Lent"]);
    assert!(scene.machine.said().iter().all(|line| line != "call pause"), "the platform was not told to hold: {:?}", scene.machine.said());
}

#[test]
fn a_go_on_that_was_pressed_with_the_pause_while_the_yes_was_made_lets_the_lease_go_and_is_not_undone() {
    let scene = scene();
    scene.look();
    scene.lets_it_work();
    assert!(scene.press(ui::Intent::Pause));
    assert!(scene.press(ui::Intent::Resume));
    run_all(&scene.queue);

    // The queued Resume belongs to the old lease. It cannot authorize the replacement.
    assert_eq!((scene.held(), scene.shown()), (Some(Pause::Person), Some(ui::PauseWhy::Person)));
    assert_eq!(scene.kinds(), ["Lent", "Ended", "Lent", "Held"]);
    assert!(scene.platform_holds_what_it_armed());
    assert!(scene.machine.said().iter().all(|line| line != "allow_resume" && line != "call resume"));

    // Only a new press on the replacement may release the platform and both pause indicators.
    assert!(scene.press(ui::Intent::Resume));
    run_all(&scene.queue);
    assert_eq!((scene.held(), scene.shown()), (None, None));
    assert_eq!(scene.machine.said().iter().filter(|line| *line == "allow_resume").count(), 1);
    assert_eq!(scene.kinds(), ["Lent", "Ended", "Lent", "Held", "Resumed"]);
}

#[test]
fn a_stop_that_was_pressed_after_a_pause_while_the_yes_was_made_leaves_nothing_lent_and_nothing_held() {
    let scene = scene();
    scene.look();
    scene.lets_it_work();
    assert!(scene.press(ui::Intent::Pause));
    let before_stop = scene.machine.said().len();
    assert!(scene.press(ui::Intent::Stop));
    // Stop revokes input synchronously, before any queued work can run.
    assert!(scene.machine.said()[before_stop..].iter().any(|line| line == "revoke"));
    run_all(&scene.queue);

    assert_eq!(scene.live.controller().lease_of(THREAD), None);
    let step = scene.strip.0.locked().step().clone();
    assert!(matches!(&step, ui::Step::Ended(ended) if ended.why == ui::EndWhy::Person), "{step:?}");
    // Stop fences the queued upgrade. Only the original lease was armed, held and ended.
    assert_eq!(scene.machine.said().iter().filter(|line| line.starts_with("arm ")).count(), 1);
    assert_eq!(scene.kinds(), ["Lent", "Held", "Ended"]);
}

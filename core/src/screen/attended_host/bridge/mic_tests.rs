//! The strip's microphone over a real assembly and a stand-in for the window's dictation: what a press of it asks, what lights it and what darkens it, and every way that a press goes stale.
//!
//! The window is the test's own: it keeps what it is asked and answers as the window's dictation does (a press that is not wanted any more is closed, one that is wanted gets its microphone). Nothing
//! is heard, nothing is recognized and no device is opened, so what is shown here is the route and its rules, not a microphone: that the Thread's own dictation begins and ends for a press is the
//! window's own test (`shell/dictation_target/tests/strip.rs`).

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::{Machine, Port};
use crate::screen::attended::{PausedBy, Standing, uninstall};
use crate::screen::attended_host::station::{Station, ThreadFacts};
use crate::screen::attended_host::tests::{Opened, THREAD, initialize, opened};
use crate::screen::attended_ui::Controller as _;
use std::sync::MutexGuard;

/// Another Thread than the one that holds the strip.
const OTHER: &str = "thread-2";

fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

fn recipient() -> ui::Recipient {
    ui::Recipient { agent: "Claude".to_string(), computer: None }
}

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

impl Own {
    fn lit(&self) -> bool {
        self.0.locked().live().is_some_and(|live| live.listening)
    }

    fn step(&self) -> ui::Step {
        self.0.locked().step().clone()
    }

    fn press(&self, intent: ui::Intent) -> Option<ui::Request> {
        self.0.locked().intend(intent)
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// A runner that keeps what it is given until the test says go.
fn kept() -> (Runner, Queue) {
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let runner: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    (runner, queue)
}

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

/// The window's own dictation, as the test stands it in: it keeps every ask, and the test answers as the window would.
#[derive(Default)]
struct Dictate {
    asked: Mutex<Vec<Arc<Press>>>,
    answered: Mutex<Vec<Arc<Press>>>,
    ended: Mutex<Vec<Ending>>,
}

impl Talks for Dictate {
    fn begin(&self, press: Arc<Press>) {
        self.asked.locked().push(press);
    }

    fn end(&self, _press: Arc<Press>, how: Ending) {
        self.ended.locked().push(how);
    }
}

impl Dictate {
    /// How many asks wait for an answer.
    fn waiting(&self) -> usize {
        self.asked.locked().len()
    }

    /// The oldest ask, taken: the window is at it.
    fn next(&self) -> Arc<Press> {
        let press = self.asked.locked().remove(0);
        self.answered.locked().push(press.clone());
        press
    }

    /// The press that the window answered last.
    fn last(&self) -> Arc<Press> {
        self.answered.locked().last().cloned().expect("the window has answered a press")
    }

    /// The window answers the oldest ask as it answers every one: a press that is not wanted any more is closed, and one that is wanted gets its microphone. Whether the microphone is open now.
    fn opens(&self) -> bool {
        let press = self.next();
        if !press.wanted() {
            press.closed();
            return false;
        }
        press.opened()
    }

    /// The oldest ask is refused (the system's leave is not given, a call has the microphone, there is no device): the press is told so.
    fn refuses(&self) {
        self.next().closed();
    }

    fn endings(&self) -> Vec<Ending> {
        self.ended.locked().clone()
    }
}

struct Scene {
    open: Opened,
    strip: Arc<Own>,
    bridge: Arc<Bridge>,
    voice: Arc<Dictate>,
}

/// The assembly with a strip and a bridge of its own, and the stand-in window joined to the microphone, or none.
fn scene_with(joined: bool) -> Scene {
    let open = opened();
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(open.live.clone(), strip.clone(), Arc::new(|job| job()));
    let voice = Arc::new(Dictate::default());
    if joined {
        bridge.join_talks(voice.clone());
    }
    Scene { open, strip, bridge, voice }
}

fn scene() -> Scene {
    scene_with(true)
}

impl Scene {
    /// The person shows a window and the controller says yes: the share goes on.
    fn share(&self) {
        let request = {
            let mut strip = self.strip.0.locked();
            strip.choose(THREAD, recipient(), window(), ui::Asked::Person).expect("a window may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        self.bridge.request(request);
        assert!(matches!(self.strip.step(), ui::Step::Live(_)), "{:?}", self.strip.step());
    }

    /// One press of the person on the strip, as the strip makes it: its model says what it means and the bridge is handed that. Whether the strip asked anything.
    fn press(&self, intent: ui::Intent) -> bool {
        let asked = self.strip.press(intent);
        let offered = asked.is_some();
        if let Some(request) = asked {
            self.bridge.request(request);
        }
        offered
    }

    /// A share is going on and the person has pressed the microphone, and the window has opened it.
    fn listening(&self) {
        self.share();
        assert!(self.press(ui::Intent::Listen(true)));
        assert!(self.voice.opens());
        assert!(self.strip.lit());
    }
}

#[test]
fn a_press_asks_the_threads_own_dictation_and_the_strip_is_lit_only_when_it_says_the_microphone_is_open() {
    let scene = scene();
    scene.share();
    assert!(scene.press(ui::Intent::Listen(true)), "the strip asks for the microphone");
    assert_eq!(scene.voice.waiting(), 1, "the window was asked for a talk");
    assert!(!scene.strip.lit(), "the press does not light it: nothing is open yet");

    assert!(scene.voice.opens());
    assert!(scene.strip.lit(), "the window opened its microphone, and now it is lit");

    // The same control shuts it: dark at once, and the window is told to hand over what was said.
    assert!(scene.press(ui::Intent::Listen(false)));
    assert!(!scene.strip.lit());
    assert_eq!(scene.voice.endings(), [Ending::Finish]);
    assert!(matches!(scene.strip.step(), ui::Step::Live(_)), "a talk that ends is not the end of the share");
}

#[test]
fn a_press_that_is_asked_again_before_the_window_answers_is_the_same_wish() {
    let scene = scene();
    scene.share();
    scene.press(ui::Intent::Listen(true));
    scene.press(ui::Intent::Listen(true));
    assert_eq!(scene.voice.waiting(), 1, "one talk is asked for, not two");
    assert!(scene.voice.opens());

    // While it is open a request to begin that still comes (a press that was late) begins nothing beside it.
    scene.bridge.request(ui::Request::Listen(true));
    assert_eq!(scene.voice.waiting(), 0);
    assert!(scene.strip.lit());
}

#[test]
fn a_refusal_leaves_the_strip_dark_and_the_next_press_asks_again() {
    let scene = scene();
    scene.share();
    scene.press(ui::Intent::Listen(true));
    scene.voice.refuses();
    assert!(!scene.strip.lit(), "the window could not or may not: nothing is lit");
    assert!(scene.voice.endings().is_empty(), "and nothing was open to end");

    assert!(scene.press(ui::Intent::Listen(true)));
    assert_eq!(scene.voice.waiting(), 1, "a refused press is over, and the person may ask again");
    assert!(scene.voice.opens());
    assert!(scene.strip.lit());
}

#[test]
fn a_talk_that_ends_by_itself_darkens_the_strip_and_the_next_press_begins_another() {
    let scene = scene();
    scene.listening();
    // A pause in the words, or a recognizer that failed: the window says its microphone is shut.
    scene.voice.last().closed();
    assert!(!scene.strip.lit());

    // The strip is dark, so its control asks to listen again, and no shut is asked of the window for a talk that ended already.
    scene.bridge.request(ui::Request::Listen(false));
    assert!(scene.voice.endings().is_empty());
    assert!(scene.press(ui::Intent::Listen(true)));
    assert_eq!(scene.voice.waiting(), 1);
    assert!(scene.voice.opens());
    assert!(scene.strip.lit());
}

#[test]
fn a_stop_that_comes_before_the_window_answers_means_that_no_talk_ever_begins() {
    let scene = scene();
    scene.share();
    scene.press(ui::Intent::Listen(true));
    let press = scene.voice.asked.locked()[0].clone();
    assert!(press.wanted());

    assert!(scene.press(ui::Intent::Stop));
    assert!(matches!(scene.strip.step(), ui::Step::Ended(_)), "{:?}", scene.strip.step());
    assert!(!press.wanted(), "the press is over with the share");
    assert!(!scene.voice.opens(), "the window finds a press that is over, and opens nothing");
    assert!(!press.opened(), "a window that was already at it is told that nothing is lit, and closes what it opened");
    assert!(!scene.strip.lit());
    assert!(scene.voice.endings().is_empty(), "nothing was open, so there is nothing to end");
}

#[test]
fn a_stop_while_the_microphone_is_open_tells_the_window_to_give_the_talk_up() {
    let scene = scene();
    scene.listening();
    assert!(scene.press(ui::Intent::Stop));
    assert_eq!(scene.voice.endings(), [Ending::Cancel], "what was heard is not handed over: the person stopped");
    assert!(matches!(scene.strip.step(), ui::Step::Ended(_)));

    // A second stop, and a press that comes after the share, ask nothing more of the window.
    assert!(!scene.press(ui::Intent::Stop));
    assert!(!scene.press(ui::Intent::Listen(true)), "the strip of a share that is over offers nothing");
    assert_eq!((scene.voice.waiting(), scene.voice.endings().len()), (0, 1));
}

/// A talk is going on, the controller ends the share one way, and the talk is given up with it. One scene at a time: the assembly of a scene is the process's only one until it is dropped.
fn the_talk_is_given_up_when(how: &str, end: impl Fn(&Scene)) {
    let scene = scene();
    scene.listening();
    end(&scene);
    assert!(matches!(scene.strip.step(), ui::Step::Ended(_)), "{how}: {:?}", scene.strip.step());
    assert_eq!(scene.voice.endings(), [Ending::Cancel], "{how}");
    assert!(!scene.strip.lit(), "{how}");
}

#[test]
fn the_controller_ending_the_share_ends_the_talk_whatever_ended_it() {
    the_talk_is_given_up_when("the lease is taken back", |scene| scene.open.live.take_back());
    the_talk_is_given_up_when("the Thread ended", |scene| scene.open.live.thread_ended(THREAD));
    the_talk_is_given_up_when("the platform revoked the lease", |scene| {
        scene.open.machine.stands(Standing::Revoked);
        scene.open.live.poll();
    });
}

#[test]
fn a_share_that_is_held_back_or_goes_on_under_a_new_yes_does_not_end_the_talk() {
    let scene = scene();
    scene.listening();
    // A yes to work replaces the lease and the share goes on under it: no talk is cut by it.
    scene.bridge.request(ui::Request::Work { scope: window() });
    assert!(matches!(scene.strip.step(), ui::Step::Live(_)), "{:?}", scene.strip.step());
    assert!(scene.strip.lit() && scene.voice.endings().is_empty());

    // The person's own hands on the window hold the lease back: the strip says so, and the talk is not the platform's to end.
    scene.open.machine.stands(Standing::Paused(PausedBy::Manual));
    scene.open.live.poll();
    assert_eq!(scene.strip.0.locked().live().and_then(|live| live.paused), Some(ui::PauseWhy::Typing));
    assert!(scene.strip.lit() && scene.voice.endings().is_empty());
}

#[test]
fn a_press_that_went_stale_while_it_waited_opens_nothing() {
    // The strip was ended behind the press, and a share of another Thread has taken its place.
    let scene = scene();
    scene.share();
    scene.press(ui::Intent::Listen(true));
    {
        let mut strip = scene.strip.0.locked();
        strip.apply(ui::Event::Ended(ui::EndWhy::Agent));
        strip.dismiss();
        strip.choose(OTHER, recipient(), window(), ui::Asked::Person).expect("a window may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks");
        strip.apply(ui::Event::Granted { frame: None });
    }
    assert!(scene.strip.0.locked().live().is_some(), "another Thread's share is on the strip");
    assert!(!scene.voice.opens(), "the press was for the share that is gone, not for this one");
    assert!(!scene.strip.lit(), "and the strip of the other Thread is not lit by it");
}

#[test]
fn a_press_that_is_over_cannot_open_or_darken_what_a_later_press_opened() {
    let scene = scene();
    scene.listening();
    let old = scene.voice.last();
    old.closed();
    assert_eq!(old.stage(), Stage::Over);
    assert!(!scene.strip.lit());

    assert!(scene.press(ui::Intent::Listen(true)));
    assert!(scene.voice.opens());
    assert!(scene.strip.lit());

    assert!(!old.opened(), "a press that was answered once is not opened again");
    old.closed();
    assert!(scene.strip.lit(), "a window that is late with its word for the old press leaves the light of the new talk as it is");
}

#[test]
fn with_no_dictation_joined_the_microphone_asks_nothing_and_stays_dark() {
    let scene = scene_with(false);
    scene.share();
    assert!(scene.press(ui::Intent::Listen(true)));
    assert!(!scene.strip.lit(), "nothing hears it, and the strip is not left lit");
    assert_eq!(scene.voice.waiting(), 0);
    assert!(scene.press(ui::Intent::Listen(false)));
    assert!(scene.voice.endings().is_empty());
}

#[test]
fn a_bridge_that_goes_leaves_no_microphone_open() {
    let scene = scene();
    scene.listening();
    let Scene { bridge, voice, .. } = scene;
    drop(bridge);
    assert_eq!(voice.endings(), [Ending::Cancel]);
}

// ---- the app's own wiring: the strip of the program, the station and the bridge that the station opens ----------------------------------

/// The wiring that the app makes at its start, over stand-ins for the Mac, for the agent and for the window's dictation: the strip is the program's own (`Desktop`), the station is what the
/// strip's press is handed to (`attended_ui::send`), and the bridge is the one the station opens for a Go.
struct Wired {
    station: Arc<Station>,
    voice: Arc<Dictate>,
    queue: Queue,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Wired {
    fn drop(&mut self) {
        ui::reset();
        uninstall();
    }
}

fn wired() -> Wired {
    let alone = ALONE.locked();
    uninstall();
    ui::reset();
    let (run, queue) = kept();
    let station = Station::new(Arc::new(Machine::new()), Arc::new(Port::new()), Arc::new(Desktop), run);
    let voice = Arc::new(Dictate::default());
    station.join_talks(voice.clone());
    station.plug();
    station.thread_began(THREAD, ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it: true, pane: Some(11) });
    station.select(Some(THREAD));
    Wired { station, voice, queue, _alone: alone }
}

impl Wired {
    /// One press of the person on the strip, as the Thread's view makes it: the strip says what it means, the connected station is handed that, and what waits on the platform is run. Whether the
    /// strip offered anything to hand over.
    fn press(&self, intent: ui::Intent) -> bool {
        let asked = ui::with(|strip| strip.intend(intent));
        let offered = asked.is_some();
        if let Some(request) = asked {
            ui::send(request);
        }
        run_all(&self.queue);
        offered
    }

    fn lit(&self) -> bool {
        ui::with(|strip| strip.live().is_some_and(|live| live.listening))
    }
}

#[test]
fn a_press_of_the_strips_microphone_goes_by_the_station_and_the_bridge_to_the_window_and_what_comes_back_lights_the_strip_that_was_pressed() {
    let wired = wired();
    ui::with(|strip| strip.choose(THREAD, recipient(), window(), ui::Asked::Person)).expect("a window may be chosen");
    assert!(wired.press(ui::Intent::Share));
    assert!(wired.station.is_open());
    assert_eq!(wired.voice.waiting(), 0, "the share asks nothing of the window's voice: the microphone is the person's own press");

    assert!(wired.press(ui::Intent::Listen(true)));
    assert_eq!(wired.voice.waiting(), 1, "the press went by the station and the bridge to the window");
    assert!(!wired.lit(), "and it is dark until the window says its microphone is open");
    assert!(wired.voice.opens());
    assert!(wired.lit());

    assert!(wired.press(ui::Intent::Listen(false)));
    assert!(!wired.lit());
    assert_eq!(wired.voice.endings(), [Ending::Finish]);

    // A second talk, and the person stops the share while it listens: the talk is given up with it, and nothing that comes late begins another.
    assert!(wired.press(ui::Intent::Listen(true)));
    assert!(wired.voice.opens());
    assert!(wired.press(ui::Intent::Stop));
    assert_eq!(wired.voice.endings(), [Ending::Finish, Ending::Cancel]);
    assert!(!wired.station.is_open(), "the lease is over and so is what the Go opened");
    assert!(!wired.press(ui::Intent::Listen(true)), "the strip of a share that is over offers nothing");
    ui::send(ui::Request::Listen(true));
    assert_eq!(wired.voice.waiting(), 0, "and a request that comes after the share asks the window for nothing");
    assert!(!wired.lit());
}

#[test]
fn a_press_that_waits_in_the_window_when_the_share_is_stopped_never_lights_the_strip_of_the_next_share() {
    let wired = wired();
    ui::with(|strip| strip.choose(THREAD, recipient(), window(), ui::Asked::Person)).expect("a window may be chosen");
    assert!(wired.press(ui::Intent::Share));
    assert!(wired.press(ui::Intent::Listen(true)));
    let waiting = wired.voice.asked.locked()[0].clone();
    assert!(wired.press(ui::Intent::Stop));

    // The person shows the same window again before the window has got to the first press.
    ui::with(|strip| {
        strip.dismiss();
        strip.choose(THREAD, recipient(), window(), ui::Asked::Person)
    })
    .expect("a window may be chosen");
    assert!(wired.press(ui::Intent::Share));
    assert!(wired.station.is_open());
    assert!(!waiting.wanted(), "the press belongs to the share that was stopped");
    assert!(!wired.voice.opens(), "the window finds it over, whatever the strip shows now");
    assert!(!wired.lit());
    assert_eq!(wired.voice.endings().len(), 0);
}
